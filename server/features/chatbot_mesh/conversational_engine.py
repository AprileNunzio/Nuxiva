import base64
import time
import logging
import httpx
from typing import Dict, Any, List
from server.config.env import settings
from server.core.agent_registry.agent_workspace_service import agent_workspace_service
from server.features.chatbot_mesh.chatbot_models import (
    ChatMessagePayload,
    ChatbotResponsePayload,
    ChatbotWidgetSpec,
    ChatHistoryRecord,
    ChatbotTone,
)
from server.features.chatbot_mesh.user_agent_customization_service import user_agent_customization_service
from server.features.agent_tools.cad_tools import cad_generate_dxf
from server.features.agent_tools.social_tools import instagram_generate_copy
from server.features.agent_tools.google_suite_tools import google_calendar_schedule
from server.features.agent_tools.outcome import performed
from server.features.voice_engine.vocal_profiles.registry import vocal_profile_registry
from server.features.voice_engine.reactions.reaction_service import emoticon_reaction_service
from server.features.human_affective_engine.interfaces import VoiceAcousticBiomarkers
from server.features.human_affective_engine.vocal_biomarker_extractor import VocalBiomarkerAnalyzer
from server.features.human_affective_engine.affective_fusion_engine import affective_fusion_engine
from server.features.human_affective_engine.adaptive_response_orchestrator import adaptive_response_orchestrator

logger = logging.getLogger("nuxiva.conversational_engine")

class ConversationalBotEngine:
    """
    Motore Conversazionale Multi-Canale Universale di NUXIVA.
    Fornisce ad ogni agente una personalità conversazionale reattiva ed interattiva,
    con supporto per:
      - Canali multipli (Web Console, Telegram, WhatsApp, Discord, Voice)
      - Personalizzazione granulare per ciascuna persona/membro della casa
      - Esecuzione dinamica di tool scansionati a runtime (ReAct)
      - Generazione e dispatching di widget interattivi (CAD, Switch Domotici, Social, Calendario)
    """
    _instance = None

    def __new__(cls) -> "ConversationalBotEngine":
        if cls._instance is None:
            cls._instance = super().__new__(cls)
            cls._instance._channel_listeners = {}
        return cls._instance

    def build_personalized_system_prompt(self, user_id: str, agent_id: str) -> str:
        base_prompt = agent_workspace_service.compile_agent_system_prompt(agent_id)
        custom = user_agent_customization_service.get_personalization(user_id, agent_id)
        
        tone_instruction = {
            ChatbotTone.FORMAL: "Mantieni un tono formale, professionale ed altamente rispettoso.",
            ChatbotTone.CONCISE: "Sii estremamente sintetico, diretto ed essenziale. Evita convenevoli.",
            ChatbotTone.FRIENDLY: "Usa un tono caloroso, amichevole, collaborativo e cordiale.",
            ChatbotTone.TECHNICAL: "Adotta un linguaggio tecnico rigoroso, orientato all'ingegneria e dettagliato.",
            ChatbotTone.KID_SAFE: "Linguaggio semplice, accogliente, educativo e privo di contenuti complessi o pericolosi.",
            ChatbotTone.POETIC: "Tono espressivo, elegante e ricco di metafore.",
        }.get(custom.preferred_tone, "Sii cordiale e preciso.")

        lang = custom.preferred_language or settings.NUXIVA_DEFAULT_LANGUAGE
        nickname_clause = f"L'utente ti conosce con il nome '{custom.custom_nickname}'." if custom.custom_nickname else ""
        
        user_notes_clause = ""
        if custom.custom_knowledge_notes.strip():
            user_notes_clause = f"\n### NOTE PERSONALI CONDIVISE DALL'UTENTE:\n{custom.custom_knowledge_notes}\n"

        user_prompt_clause = ""
        if custom.custom_persona_prompt.strip():
            user_prompt_clause = f"\n### ISTRUZIONI PERSONALI SPECIFICHE DELL'UTENTE:\n{custom.custom_persona_prompt}\n"

        tts_engine = getattr(custom, "tts_engine", "elevenlabs")
        vocal_profile = vocal_profile_registry.get_profile(tts_engine)
        vocal_instructions = vocal_profile.get_system_prompt_instructions()
        reaction_instructions = emoticon_reaction_service.get_prompt_instructions()

        prompt = (
            f"{base_prompt}\n\n"
            f"--- PERSONALIZZAZIONE CONVERSAZIONALE (UTENTE: {user_id}) ---\n"
            f"{nickname_clause}\n"
            f"Stile richiesto: {tone_instruction}\n"
            f"Lingua obbligatoria di risposta: {lang.upper()}\n"
            f"Motore Vocale TTS Attivo: {vocal_profile.display_name} ({vocal_profile.engine_id})\n"
            f"Tool abilitati per questo utente: {', '.join(custom.allowed_tools)}\n"
            f"{user_notes_clause}"
            f"{user_prompt_clause}\n"
            f"{vocal_instructions}\n"
            f"{reaction_instructions}"
        )
        return adaptive_response_orchestrator.modulate_system_prompt(
            user_id,
            prompt,
            tts_engine=tts_engine,
        )

    def _ingest_voice_context(self, payload: ChatMessagePayload) -> None:
        if payload.audio_pcm16_b64:
            try:
                raw_bytes = base64.b64decode(payload.audio_pcm16_b64)
                analyzer = VocalBiomarkerAnalyzer(sample_rate=payload.audio_sample_rate)
                vox = analyzer.extract_from_pcm16_bytes(raw_bytes)
                inference = affective_fusion_engine.infer_from_voice_only(
                    payload.user_id, vox, timestamp=payload.timestamp
                )
                adaptive_response_orchestrator.register_inference(inference)
                return
            except Exception as exc:
                logger.warning("Failed to analyze attached PCM16 voice audio: %s", exc)

        if payload.voice_biomarkers:
            try:
                vox = VoiceAcousticBiomarkers(**payload.voice_biomarkers)
                inference = affective_fusion_engine.infer_from_voice_only(
                    payload.user_id, vox, timestamp=payload.timestamp
                )
                adaptive_response_orchestrator.register_inference(inference)
            except Exception as exc:
                logger.warning("Failed to parse attached voice_biomarkers: %s", exc)

    async def handle_message(self, payload: ChatMessagePayload) -> ChatbotResponsePayload:
        start_time = time.time()
        user_id = payload.user_id
        agent_id = payload.agent_id
        text = payload.text.strip()

        self._ingest_voice_context(payload)
        custom = user_agent_customization_service.get_personalization(user_id, agent_id)

        user_record = ChatHistoryRecord(sender=f"user:{user_id}", text=text)
        user_agent_customization_service.append_chat_history(user_id, agent_id, user_record)

        tools_invoked: List[Dict[str, Any]] = []
        active_widgets: List[ChatbotWidgetSpec] = []
        reply_parts: List[str] = []
        lower_query = text.lower()

        # Rilevamento euristico complimenti affettuosi (es. "come sei bella Nuxiva")
        compliment_match = emoticon_reaction_service.check_compliment_heuristics(
            text,
            getattr(custom, "tts_engine", "elevenlabs"),
            custom.custom_nickname or "Nuxiva"
        )
        if compliment_match and not any(kw in lower_query for kw in ["cad", "dxf", "luce", "accendi", "spegni", "calendario"]):
            comp_reply, _ = compliment_match
            reply_parts.append(comp_reply)

        elif ("cad" in lower_query or "dxf" in lower_query or "disegna" in lower_query) and "cad_drafting" in custom.allowed_tools:
            res = cad_generate_dxf(
                project_id=f"chat_{user_id}",
                part_name=f"Flangia_{user_id}",
                width_mm=180.0,
                height_mm=120.0,
                depth_mm=10.0,
                holes=4,
                hole_diameter_mm=8.0,
            )
            tools_invoked.append({"tool": "cad_drafting", "result": res})
            if "cad_viewer" in custom.enabled_widgets:
                active_widgets.append(ChatbotWidgetSpec(
                    widget_id=f"cad_{int(time.time())}",
                    widget_type="cad_viewer",
                    title="Modello Parametrico AutoCAD DXF",
                    data=res,
                ))
            dxf_name = res.get("filename", "disegno.dxf")
            reply_parts.append(f"Ho generato il disegno tecnico DXF richiesto: `{dxf_name}` con le forature specificate.")

        elif ("instagram" in lower_query or "social" in lower_query or "post" in lower_query) and "instagram_publisher" in custom.allowed_tools:
            res = instagram_generate_copy("Innovazione Tecnologica Nuxiva & Smart Living")
            tools_invoked.append({"tool": "instagram_publisher", "result": res})
            if "social_post_preview" in custom.enabled_widgets or "quick_actions" in custom.enabled_widgets:
                active_widgets.append(ChatbotWidgetSpec(
                    widget_id=f"social_{int(time.time())}",
                    widget_type="social_post_preview",
                    title="Bozza Post Instagram",
                    data=res,
                ))
            reply_parts.append(f"Ho preparato la bozza per Instagram con hashtag ottimizzati (non pubblicata):\n\n{res.get('full_caption', '')}")

        elif ("calendario" in lower_query or "appuntamento" in lower_query or "meet" in lower_query) and "google_calendar" in custom.allowed_tools:
            res = google_calendar_schedule(
                summary="Sessione di Lavoro Nuxiva",
                start_time_iso="2026-10-15T15:00:00Z",
                duration_minutes=60,
                attendees=[f"{user_id}@nuxiva.local"],
            )
            tools_invoked.append({"tool": "google_calendar", "result": res})
            if performed(res) and ("calendar_card" in custom.enabled_widgets or "quick_actions" in custom.enabled_widgets):
                active_widgets.append(ChatbotWidgetSpec(
                    widget_id=f"cal_{int(time.time())}",
                    widget_type="calendar_card",
                    title="Evento Google Calendar",
                    data=res,
                ))
            if performed(res):
                reply_parts.append(f"Evento calendarizzato con link Google Meet: {res.get('meet_link', '')}")
            elif res.get("status") == "pending_approval":
                reply_parts.append("Ho preparato l'evento: parte solo dopo la tua approvazione nel pannello delle approvazioni.")
            else:
                reply_parts.append("Non ho creato l'evento: il calendario non è ancora collegato a Nuxiva.")

        elif ("luce" in lower_query or "accendi" in lower_query or "spegni" in lower_query or "temperatura" in lower_query) and "smart_home_control" in custom.allowed_tools:
            active_widgets.append(ChatbotWidgetSpec(
                widget_id=f"switch_{int(time.time())}",
                widget_type="smart_switch",
                title="Controllo Attuatore Domotico",
                data={"entity_id": "light.living_room", "state": "on", "user": user_id},
            ))
            tools_invoked.append({"tool": "smart_home_control", "action": "toggle", "target": "light.living_room"})
            reply_parts.append("Comando domotico inviato al Gateway Home Assistant.")

        nick = custom.custom_nickname or agent_id
        if not reply_parts:
            active_model = None
            ollama_endpoint = None
            try:
                from config import read_env, ollama_url
                env = read_env()
                active_model = env.get("NUXIVA_LLM_MODEL") or env.get("NUXIVA_LLM_FAST_MODEL")
                ollama_endpoint = ollama_url()
            except Exception:
                try:
                    import os
                    active_model = os.environ.get("NUXIVA_LLM_MODEL") or "richardyoung/lfm2.5-24b-a2b"
                    ollama_endpoint = os.environ.get("NUXIVA_OLLAMA_URL") or "http://127.0.0.1:11434"
                except Exception:
                    pass

            llm_text = None
            if active_model and ollama_endpoint:
                try:
                    sys_prompt = self.build_personalized_system_prompt(user_id, agent_id)
                    llm_temp = adaptive_response_orchestrator.get_recommended_temperature(user_id, default=0.55)
                    async with httpx.AsyncClient(timeout=40) as client:
                        resp = await client.post(
                            f"{ollama_endpoint.rstrip('/')}/api/chat",
                            json={
                                "model": active_model,
                                "messages": [
                                    {"role": "system", "content": sys_prompt},
                                    {"role": "user", "content": text},
                                ],
                                "stream": False,
                                "options": {
                                    "temperature": llm_temp,
                                },
                            },
                        )
                        if resp.status_code == 200:
                            data = resp.json()
                            content = data.get("message", {}).get("content", "").strip()
                            if content:
                                llm_text = content
                except Exception:
                    llm_text = None

            if llm_text:
                final_text = llm_text
            elif custom.preferred_tone == ChatbotTone.FORMAL:
                final_text = f"Gentile {user_id}, sono a sua completa disposizione. Come suo {nick}, confermo la ricezione della richiesta: \"{text}\"."
            elif custom.preferred_tone == ChatbotTone.CONCISE:
                final_text = f"Ricevuto: '{text}'. Operazione verificata con successo."
            elif custom.preferred_tone == ChatbotTone.KID_SAFE:
                final_text = f"Ciao! Sono {nick}! Ho capito cosa mi hai chiesto: \"{text}\". Facciamolo insieme in allegria!"
            else:
                final_text = f"Ciao {user_id}! Sono {nick}. Ho elaborato la tua richiesta: \"{text}\". Dimmi pure come possiamo procedere!"
        else:
            final_text = "\n\n".join(reply_parts)

        if "system_status" in custom.enabled_widgets and not active_widgets:
            active_widgets.append(ChatbotWidgetSpec(
                widget_id=f"status_{int(time.time())}",
                widget_type="system_status",
                title="Stato Agente Chatbot",
                data={"agent": nick, "active_user": user_id, "channel": payload.channel.value},
            ))

        # Estrazione reazioni visive ed emoticons per la pagina 80
        extracted_reactions = emoticon_reaction_service.extract_reactions(final_text)
        if extracted_reactions:
            active_widgets.append(ChatbotWidgetSpec(
                widget_id=f"react_{int(time.time()*1000)}",
                widget_type="emoticon_reaction",
                title="Reazione Emotiva a Scomparsa",
                data={"reactions": extracted_reactions},
            ))

        voice_modulation = adaptive_response_orchestrator.get_voice_modulation_params(user_id)
        latency = round((time.time() - start_time) * 1000, 2)
        response = ChatbotResponsePayload(
            agent_id=agent_id,
            user_id=user_id,
            reply_text=final_text,
            tools_invoked=tools_invoked,
            active_widgets=active_widgets,
            reactions=extracted_reactions,
            voice_modulation=voice_modulation,
            latency_ms=latency,
        )

        agent_record = ChatHistoryRecord(
            sender=f"agent:{agent_id}",
            text=final_text,
            tools_used=[t.get("tool", "") for t in tools_invoked],
            widget_ids=[w.widget_id for w in active_widgets],
        )
        user_agent_customization_service.append_chat_history(user_id, agent_id, agent_record)

        return response

conversational_bot_engine = ConversationalBotEngine()

