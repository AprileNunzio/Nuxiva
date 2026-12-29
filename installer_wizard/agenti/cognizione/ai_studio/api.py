import re
import time
from typing import Any, Dict, List, Optional
from fastapi.responses import StreamingResponse
from fastapi import APIRouter, Depends, HTTPException, Query, UploadFile, File
from pydantic import BaseModel, Field
from access import require_admin
from .models import Attachment
from .preset_service import VALID_MODES
from .inference_service import StudioBrainUnavailable
from .service import StudioService
from .streaming_service import StreamingService
from .voice_log.api import routes as voice_routes
from .solar_link.api import routes as solar_routes

admin_routes = APIRouter(prefix="/api/ai_studio", tags=["ai_studio"])
admin_routes.include_router(voice_routes)
admin_routes.include_router(solar_routes)

service = StudioService()

UPLOAD_MAX = 25 * 1024 * 1024
SAFE_NAME_RE = re.compile(r"^[\w\s\-\.\,\:\(\)\[\]]{1,120}$", re.UNICODE)


class ProjectCreateRequest(BaseModel):
    name: str = Field(..., min_length=1, max_length=120)
    description: str = Field("", max_length=1000)
    instructions: str = Field("", max_length=5000)
    smb_folder: str = Field("", max_length=255)


class ProjectUpdateRequest(BaseModel):
    name: str = Field(..., min_length=1, max_length=120)
    description: str = Field("", max_length=1000)
    instructions: str = Field("", max_length=5000)
    smb_folder: str = Field("", max_length=255)


class KnowledgeAddRequest(BaseModel):
    name: str = Field(..., min_length=1, max_length=160)
    content: str = Field(..., min_length=1, max_length=400000)


class CompareModesRequest(BaseModel):
    prompt: str = Field(..., min_length=1, max_length=20000)
    modes: Optional[List[str]] = None
    project_id: Optional[str] = None


class CodeExecuteRequest(BaseModel):
    code: str = Field(..., min_length=1, max_length=100000)
    language: str = Field("python", max_length=32)
    artifact_id: Optional[str] = None


class PresetCreateRequest(BaseModel):
    name: str = Field(..., min_length=1, max_length=80)
    description: str = Field("", max_length=300)
    system_prompt: str = Field("", max_length=6000)
    model_mode: str = Field("reasoning", max_length=32)
    project_id: Optional[str] = Field(None, max_length=120)


class ThreadCreateRequest(BaseModel):
    title: str = Field("Nuova conversazione", max_length=120)
    project_id: Optional[str] = None
    model_mode: str = Field("reasoning", max_length=32)


class ThreadUpdateRequest(BaseModel):
    title: Optional[str] = Field(None, max_length=120)
    pinned: Optional[bool] = None
    model_mode: Optional[str] = Field(None, max_length=32)


class AttachmentPayload(BaseModel):
    name: str
    size: int
    mime_type: str
    kind: str
    path: str
    data_url: Optional[str] = None


class MessageSendRequest(BaseModel):
    content: str = Field(..., min_length=1, max_length=100000)
    preset_id: Optional[str] = Field(None, max_length=64)
    model_mode: Optional[str] = Field(None, max_length=32)
    attachments: Optional[List[AttachmentPayload]] = None


class MemoryLearnRequest(BaseModel):
    content: str = Field(..., min_length=1, max_length=2000)
    source: str = Field("written_chat", max_length=32)
    speaker: str = Field("", max_length=64)
    tags: Optional[List[str]] = None


class SmbSaveRequest(BaseModel):
    folder: str = Field(..., max_length=255)
    filename: str = Field(..., max_length=120)
    content: str


def _mode(value: Optional[str]) -> Optional[str]:
    if value is None:
        return None
    if value not in VALID_MODES:
        raise HTTPException(status_code=400, detail="Invalid model mode")
    return value


@admin_routes.get("/projects")
async def list_projects(_=Depends(require_admin)) -> List[Dict[str, Any]]:
    return [p.to_dict() for p in service.store.list_projects()]


@admin_routes.post("/projects")
async def create_project(body: ProjectCreateRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    project = service.create_project(
        name=body.name,
        description=body.description,
        instructions=body.instructions,
        smb_folder=body.smb_folder,
    )
    return project.to_dict()


@admin_routes.put("/projects/{project_id}")
async def update_project(project_id: str, body: ProjectUpdateRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    updated = service.update_project(
        project_id=project_id,
        name=body.name,
        description=body.description,
        instructions=body.instructions,
        smb_folder=body.smb_folder,
    )
    if not updated:
        raise HTTPException(status_code=404, detail="Progetto non trovato")
    return updated.to_dict()


@admin_routes.delete("/projects/{project_id}")
async def delete_project(project_id: str, _=Depends(require_admin)) -> Dict[str, str]:
    service.store.delete_project(project_id)
    service.knowledge.delete_project(project_id)
    service.audit.append(str(_ or "admin"), "project.delete", f"project={project_id}")
    return {"status": "ok"}


@admin_routes.get("/threads")
async def list_threads(project_id: Optional[str] = Query(None, max_length=120), _=Depends(require_admin)) -> List[Dict[str, Any]]:
    return [t.to_dict() for t in service.store.list_threads(project_id=project_id)]


@admin_routes.post("/threads")
async def create_thread(body: ThreadCreateRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    thread = service.create_thread(
        title=body.title,
        project_id=body.project_id,
        model_mode=body.model_mode,
    )
    return thread.to_dict()


@admin_routes.put("/threads/{thread_id}")
async def update_thread(thread_id: str, body: ThreadUpdateRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    updated = service.update_thread(
        thread_id=thread_id,
        title=body.title,
        pinned=body.pinned,
        model_mode=body.model_mode,
    )
    if not updated:
        raise HTTPException(status_code=404, detail="Conversazione non trovata")
    return updated.to_dict()


@admin_routes.post("/threads/{thread_id}/fork")
async def fork_thread_endpoint(thread_id: str, _=Depends(require_admin)) -> Dict[str, Any]:
    forked = service.store.fork_thread(thread_id)
    if not forked:
        raise HTTPException(status_code=404, detail="Conversazione non trovata")
    service.audit.append(
        str(_ or "admin"),
        "thread.fork",
        f"parent={thread_id} forked={forked.id}",
    )
    return forked.to_dict()


@admin_routes.delete("/threads/{thread_id}")
async def delete_thread(thread_id: str, _=Depends(require_admin)) -> Dict[str, str]:
    service.store.delete_thread(thread_id)
    return {"status": "ok"}


def _require_project(project_id: str) -> None:
    if not service.store.get_project(project_id):
        raise HTTPException(status_code=404, detail="Project not found")


@admin_routes.get("/projects/{project_id}/knowledge")
async def list_knowledge(project_id: str, _=Depends(require_admin)) -> List[Dict[str, Any]]:
    _require_project(project_id)
    return service.knowledge.list_documents(project_id)


@admin_routes.post("/projects/{project_id}/knowledge")
async def add_knowledge(project_id: str, body: KnowledgeAddRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    _require_project(project_id)
    doc = service.knowledge.add_document(project_id, body.name.strip(), body.content)
    service.audit.append(str(_ or "admin"), "knowledge.add", f"project={project_id} doc={doc['id']} name={doc['name']}")
    return doc


@admin_routes.delete("/projects/{project_id}/knowledge/{doc_id}")
async def delete_knowledge(project_id: str, doc_id: str, _=Depends(require_admin)) -> Dict[str, str]:
    _require_project(project_id)
    if not service.knowledge.delete_document(project_id, doc_id):
        raise HTTPException(status_code=404, detail="Document not found")
    service.audit.append(str(_ or "admin"), "knowledge.delete", f"project={project_id} doc={doc_id}")
    return {"status": "deleted"}


@admin_routes.get("/projects/{project_id}/knowledge/search")
async def search_knowledge(project_id: str, q: str = Query("", max_length=300), _=Depends(require_admin)) -> List[Dict[str, Any]]:
    _require_project(project_id)
    return service.knowledge.search(project_id, q)


@admin_routes.post("/models/compare")
async def compare_modes_endpoint(body: CompareModesRequest, _=Depends(require_admin)) -> List[Dict[str, Any]]:
    try:
        res = await service.compare_modes(body.prompt, body.modes, body.project_id)
    except StudioBrainUnavailable as exc:
        raise HTTPException(status_code=503, detail=f"brain_unavailable: {exc}")
    service.audit.append(
        str(_ or "admin"),
        "models.compare",
        f"modes={[r['mode'] for r in res]} prompt_len={len(body.prompt)}",
    )
    return res


@admin_routes.post("/sandbox/run")
async def execute_code(body: CodeExecuteRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    res = await service.execution.execute_code(body.code, body.language)
    service.audit.append(
        str(_ or "admin"),
        "code.execute",
        f"lang={body.language} ok={res['ok']} exit={res['exit_code']} dur_ms={res['duration_ms']}",
    )
    return res


@admin_routes.get("/presets")
async def list_presets(project_id: Optional[str] = Query(None, max_length=120), _=Depends(require_admin)) -> List[Dict[str, Any]]:
    return service.presets.list(project_id)


@admin_routes.post("/presets")
async def create_preset(body: PresetCreateRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    if body.model_mode not in VALID_MODES:
        raise HTTPException(status_code=422, detail="Invalid model_mode")
    if body.project_id:
        _require_project(body.project_id)
    preset = service.presets.create(
        body.name.strip(), body.system_prompt, body.description, body.model_mode, body.project_id
    )
    service.audit.append(str(_ or "admin"), "preset.create", f"preset={preset['id']} name={preset['name']}")
    return preset


@admin_routes.delete("/presets/{preset_id}")
async def delete_preset(preset_id: str, _=Depends(require_admin)) -> Dict[str, str]:
    if not service.presets.delete(preset_id):
        raise HTTPException(status_code=404, detail="Preset not found")
    service.audit.append(str(_ or "admin"), "preset.delete", f"preset={preset_id}")
    return {"status": "deleted"}


@admin_routes.get("/audit")
async def list_audit(
    limit: int = Query(100, ge=1, le=500),
    action: str = Query("", max_length=40),
    _=Depends(require_admin),
) -> List[Dict[str, Any]]:
    return service.audit.list(limit, action)


@admin_routes.get("/audit/verify")
async def verify_audit(_=Depends(require_admin)) -> Dict[str, Any]:
    return service.audit.verify()


@admin_routes.get("/threads/{thread_id}/messages")
async def list_messages(thread_id: str, _=Depends(require_admin)) -> List[Dict[str, Any]]:
    return service.reactions.decorate([m.to_dict() for m in service.store.list_messages(thread_id)])


class ReactionRequest(BaseModel):
    emoji: str = Field(..., min_length=1, max_length=16)


class FeedbackRequest(BaseModel):
    value: Optional[str] = Field(None, pattern=r"^(positive|negative)$")


@admin_routes.post("/threads/{thread_id}/messages/{message_id}/reactions")
async def toggle_reaction(thread_id: str, message_id: str, body: ReactionRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    try:
        marks = service.reactions.toggle(thread_id, message_id, body.emoji, str(_ or "admin"))
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc))
    if marks is None:
        raise HTTPException(status_code=404, detail="Message not found")
    return marks


@admin_routes.put("/threads/{thread_id}/messages/{message_id}/feedback")
async def set_feedback(thread_id: str, message_id: str, body: FeedbackRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    marks = service.reactions.set_feedback(thread_id, message_id, body.value)
    if marks is None:
        raise HTTPException(status_code=404, detail="Message not found")
    service.audit.append(str(_ or "admin"), "message.feedback", f"thread={thread_id} message={message_id} value={body.value or '-'}")
    return marks


@admin_routes.post("/threads/{thread_id}/messages")
async def send_message(thread_id: str, body: MessageSendRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    attachments: List[Attachment] = []
    if body.attachments:
        for a in body.attachments:
            attachments.append(
                Attachment(
                    id=f"att_{int(time.time())}",
                    name=a.name,
                    size=a.size,
                    mime_type=a.mime_type,
                    kind=a.kind,
                    path=a.path,
                    data_url=a.data_url,
                )
            )

    try:
        msg = await service.send_message(
            thread_id=thread_id,
            content=body.content,
            attachments=attachments,
            preset_id=body.preset_id,
            actor=str(_ or "admin"),
            model_mode=_mode(body.model_mode),
        )
    except StudioBrainUnavailable as exc:
        raise HTTPException(status_code=503, detail=f"brain_unavailable: {exc}")
    return msg.to_dict()


@admin_routes.post("/threads/{thread_id}/stream")
async def stream_message_endpoint(thread_id: str, body: MessageSendRequest, _=Depends(require_admin)):
    attachments: List[Attachment] = []
    if body.attachments:
        for a in body.attachments:
            attachments.append(
                Attachment(
                    id=f"att_{int(time.time())}",
                    name=a.name,
                    size=a.size,
                    mime_type=a.mime_type,
                    kind=a.kind,
                    path=a.path,
                    data_url=a.data_url,
                )
            )

    gen = StreamingService.stream_message(
        service_ref=service,
        thread_id=thread_id,
        content=body.content,
        attachments=attachments,
        preset_id=body.preset_id,
        actor=str(_ or "admin"),
        model_mode=_mode(body.model_mode),
    )
    return StreamingResponse(gen, media_type="text/event-stream", headers={"Cache-Control": "no-store", "X-Accel-Buffering": "no"})


@admin_routes.get("/memory/facts")
async def list_memory_facts(q: str = Query("", max_length=300), _=Depends(require_admin)) -> List[Dict[str, Any]]:
    if q.strip():
        facts = service.memory.recall(q, limit=20)
    else:
        facts = service.memory.get_all_facts()[:50]
    return [f.to_dict() for f in facts]


@admin_routes.post("/memory/learn")
async def learn_memory(body: MemoryLearnRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    fact = service.memory.learn(
        content=body.content,
        source=body.source,
        speaker=body.speaker,
        tags=body.tags,
    )
    return fact.to_dict()


@admin_routes.post("/memory/consolidate")
async def consolidate_memory(_=Depends(require_admin)) -> Dict[str, Any]:
    stats = service.memory.consolidate_and_prune()
    return {"status": "ok", **stats}



@admin_routes.get("/smb/tree")
async def smb_tree(folder: str = Query("", max_length=255), _=Depends(require_admin)) -> List[Dict[str, Any]]:
    try:
        items = service.smb.list_folder(folder)
        return [i.to_dict() for i in items]
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc))


@admin_routes.post("/smb/save")
async def smb_save(body: SmbSaveRequest, _=Depends(require_admin)) -> Dict[str, Any]:
    try:
        rel_path = service.smb.save_file(body.folder, body.filename, body.content)
        unc = service.smb.get_unc_path(rel_path)
        return {"status": "ok", "relative_path": rel_path, "unc_path": unc}
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc))


@admin_routes.post("/upload")
async def upload_attachment(file: UploadFile = File(...), _=Depends(require_admin)) -> Dict[str, Any]:
    from config import STATE_DIR
    target_dir = STATE_DIR / "uploads"
    target_dir.mkdir(parents=True, exist_ok=True)
    clean_name = re.sub(r"[^A-Za-z0-9._ -]+", "_", file.filename or "file.bin")
    file_path = target_dir / f"{int(time.time())}_{clean_name}"
    content = await file.read(UPLOAD_MAX + 1)
    if len(content) > UPLOAD_MAX:
        raise HTTPException(status_code=413, detail="File too large")
    file_path.write_bytes(content)
    file_path.chmod(0o600)
    return {
        "name": file.filename,
        "size": len(content),
        "mime_type": file.content_type or "application/octet-stream",
        "path": str(file_path),
    }
