from typing import Dict, Any, List, Optional
from server.core.scanner.base import DiscoveryManifest
from server.features.agent_tools.base import BaseAgentTool
from server.features.agent_tools.outcome import APPROVAL_QUEUE_MISSING, INTEGRATION_MISSING, not_configured

def google_gmail_send(to: str, subject: str, body_text: str, is_draft: bool = True) -> Dict[str, Any]:
    return not_configured(
        "google_suite",
        "gmail_draft" if is_draft else "gmail_send",
        INTEGRATION_MISSING if is_draft else APPROVAL_QUEUE_MISSING,
        to=to,
        subject=subject,
        body_preview=body_text[:120],
    )

def google_calendar_schedule(
    summary: str,
    start_time_iso: str,
    duration_minutes: int = 60,
    attendees: Optional[List[str]] = None,
    location: str = "Google Meet",
) -> Dict[str, Any]:
    return not_configured(
        "google_suite",
        "calendar_schedule",
        INTEGRATION_MISSING,
        summary=summary,
        start_time=start_time_iso,
        duration_minutes=duration_minutes,
        attendees=list(attendees or []),
        location=location,
    )

def google_sheets_sync(
    spreadsheet_id: str,
    sheet_name: str,
    action: str = "append",
    rows: Optional[List[List[Any]]] = None,
) -> Dict[str, Any]:
    return not_configured(
        "google_suite",
        "sheets_sync",
        INTEGRATION_MISSING,
        spreadsheet_id=spreadsheet_id,
        sheet_name=sheet_name,
        sheet_action=action,
        rows_pending=len(rows) if rows else 0,
    )

class GoogleSuiteTool(BaseAgentTool):
    @property
    def manifest(self) -> DiscoveryManifest:
        return DiscoveryManifest(
            id="google_suite",
            name="Google Workspace Suite",
            category="tool",
            description="Integrazione con Gmail, Google Calendar e Google Sheets.",
            icon="📅",
            parameters={
                "type": "object",
                "properties": {
                    "service": {"type": "string", "enum": ["gmail", "calendar", "sheets"]},
                    "to": {"type": "string"},
                    "subject": {"type": "string"},
                    "body_text": {"type": "string"},
                    "summary": {"type": "string"},
                    "start_time_iso": {"type": "string"},
                },
                "required": ["service"],
            },
            metadata={"alias": "google"},
        )

    async def execute(self, service: str, **kwargs: Any) -> Dict[str, Any]:
        if service == "gmail":
            return google_gmail_send(
                to=kwargs.get("to", ""),
                subject=kwargs.get("subject", ""),
                body_text=kwargs.get("body_text", ""),
                is_draft=kwargs.get("is_draft", True),
            )
        elif service == "calendar":
            return google_calendar_schedule(
                summary=kwargs.get("summary", ""),
                start_time_iso=kwargs.get("start_time_iso", ""),
                duration_minutes=kwargs.get("duration_minutes", 60),
                attendees=kwargs.get("attendees"),
                location=kwargs.get("location", "Google Meet"),
            )
        elif service == "sheets":
            return google_sheets_sync(
                spreadsheet_id=kwargs.get("spreadsheet_id", ""),
                sheet_name=kwargs.get("sheet_name", "Sheet1"),
                action=kwargs.get("action", "append"),
                rows=kwargs.get("rows"),
            )
        return {"status": "error", "message": f"Service '{service}' unsupported"}
