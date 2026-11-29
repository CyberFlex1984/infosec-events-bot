"""Парсер мероприятий CyberCamp (cybercamp.su) через внутренний API."""

from __future__ import annotations

from urllib.parse import urljoin

from pydantic import BaseModel, ConfigDict, Field

from ..event import Event
from ..exceptions import ParseError
from ..http import HttpClient
from .utils import clean_html_text, parse_local_datetime

NAME = "CyberCamp"
TAG = "cybercamp"

CATALOG_URL = "https://cybercamp.su/catalog?tab=events"
EVENTS_API_URL = "https://cybercamp.su/api/proxy/events?all_seasons=true"
BASE_URL = "https://cybercamp.su"


class CyberCampEvent(BaseModel):
    model_config = ConfigDict(populate_by_name=True)

    id: str
    name: str
    slug: str
    event_type: str = Field(alias="type")
    subtitle: str
    description: str
    location: str
    format: str
    stage: str
    is_published: bool = Field(alias="isPublished")
    starts_at: str = Field(alias="startsAt")
    ends_at: str | None = Field(default=None, alias="endsAt")


class ApiResponse(BaseModel):
    success: bool
    message: str
    data: list[CyberCampEvent]


async def parse(client: HttpClient) -> list[Event]:
    response = await client.get(CATALOG_URL)

    set_cookie = response.headers.get("Set-Cookie")
    if not set_cookie:
        raise ParseError("Не получилось получить куки с платформы CyberCamp")
    session_cookie = set_cookie.split(";", 1)[0]

    api_response = await client.get(
        EVENTS_API_URL,
        headers={"Cookie": f"{session_cookie}; ccp_cookie_ok=1"},
    )

    payload = ApiResponse.model_validate_json(api_response.text)

    if not payload.success:
        raise ParseError(f"API CyberCamp вернул success=false: {payload.message}")

    events: list[Event] = []
    for item in payload.data:
        description = clean_html_text(item.description)

        events.append(
            Event(
                title=clean_html_text(item.name),
                starts_at=parse_local_datetime(item.starts_at),
                ends_at=(
                    parse_local_datetime(item.ends_at) if item.ends_at is not None else None
                ),
                timezone="Europe/Moscow",
                city=None,
                description=description or None,
                url=urljoin(BASE_URL, f"events/{item.slug}"),
            )
        )

    return events
