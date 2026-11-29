"""Парсер мероприятий BI.ZONE (bi.zone) через Bitrix AJAX API."""

from __future__ import annotations

from datetime import datetime
from typing import Any
from urllib.parse import urljoin
from zoneinfo import ZoneInfo

from bs4 import BeautifulSoup
from pydantic import BaseModel, ConfigDict, Field

from ..event import Event
from ..exceptions import ParseError
from ..http import HttpClient
from .utils import MONTHS_RU, clean_html_text

NAME = "BI.ZONE"
TAG = "bizone"

PAGE_URL = "https://bi.zone/expertise/events/"
AJAX_URL = "https://bi.zone/bitrix/services/main/ajax.php"
BASE_URL = "https://bi.zone"

TIMEZONE = ZoneInfo("Europe/Moscow")


class ApiError(BaseModel):
    model_config = ConfigDict(populate_by_name=True)

    code: str
    message: str
    custom_data: dict[str, Any] | None = Field(default=None, alias="customData")


class ApiEvent(BaseModel):
    model_config = ConfigDict(populate_by_name=True)

    id: int
    detail_url: str = Field(alias="detailUrl")
    badge: str
    title: str
    description: str
    ext_info: str | None = Field(default=None, alias="extInfo")
    bg_desktop: str = Field(alias="bgDesktop")
    bg_mobile: str = Field(alias="bgMobile")
    date_start: str = Field(alias="dateStart")
    date_reg_end: int = Field(alias="dateRegEnd")
    is_light: bool = Field(alias="isLight")


class ApiResponse(BaseModel):
    status: str
    data: list[ApiEvent] | None
    errors: list[ApiError]


async def parse(client: HttpClient) -> list[Event]:
    response = await client.get(PAGE_URL)

    # Bitrix отдаёт сессию в Set-Cookie, дальше её нужно передать вручную.
    cookies = response.headers.getall("Set-Cookie", [])
    bitrix_cookie = next(
        (cookie.split(";", 1)[0] for cookie in cookies if "BITRIX_PHPSESSID=" in cookie),
        None,
    )
    if bitrix_cookie is None:
        raise ParseError("Не получилось получить Cookie с платформы BI.ZONE")

    soup = BeautifulSoup(response.text, "lxml")
    app_el = soup.select_one(
        'div[id="app"][data-site-id][data-sess-id][data-lang]'
        '[data-cookieprefix="BITRIX_SM_PROD"]'
    )
    if app_el is None:
        raise ParseError("Не удалось из страницы BI.ZONE извлечь CSRF токен")

    csrf_token = app_el.get("data-sess-id")
    site_id = app_el.get("data-site-id")
    if not csrf_token or not site_id:
        raise ParseError("Не удалось из страницы BI.ZONE извлечь CSRF токен")

    ajax_response = await client.get(
        f"{AJAX_URL}?SITE_ID={site_id}&action=bizone:main.api.popup.getEvents",
        headers={
            "Cookie": bitrix_cookie,
            "X-Bitrix-Csrf-Token": csrf_token,
            "X-Bitrix-Site-Id": site_id,
        },
    )

    payload = ApiResponse.model_validate_json(ajax_response.text)

    if payload.status != "success":
        details = "; ".join(f"{error.code}: {error.message}" for error in payload.errors)
        raise ParseError(f"API вернул статус {payload.status}: {details}")

    if payload.data is None:
        raise ParseError("API вернул null вместо data")

    events: list[Event] = []
    for item in payload.data:
        events.append(
            Event(
                title=clean_html_text(item.title),
                starts_at=parse_date_start(item.date_start),
                ends_at=None,
                timezone="Europe/Moscow",
                city=None,
                description=clean_html_text(item.description),
                url=urljoin(BASE_URL, item.detail_url),
            )
        )

    return events


def parse_date_start(value: str, *, now: datetime | None = None) -> datetime:
    """Разбор date_start вида «25 ноября, четверг, 10:00».

    Год не указан: берём текущий год (Europe/Moscow), а если дата уже
    прошла — следующий год.
    """
    parts = [part.strip() for part in value.split(",")]

    date_part = parts[0] if parts else ""
    if not date_part:
        raise ParseError(f"Нет даты в date_start: {value}")

    # День недели пока не используем.
    if len(parts) < 2:
        raise ParseError(f"Нет дня недели в date_start: {value}")

    time_part = parts[2] if len(parts) > 2 else ""
    if not time_part:
        raise ParseError(f"Нет времени в date_start: {value}")

    date_bits = date_part.split()
    if not date_bits:
        raise ParseError(f"Нет числа месяца в date_start: {value}")
    try:
        day = int(date_bits[0])
    except ValueError as err:
        raise ParseError(f"Нет числа месяца в date_start: {value}") from err

    if len(date_bits) < 2:
        raise ParseError(f"Нет названия месяца в date_start: {value}")
    month_name = date_bits[1]
    month = MONTHS_RU.get(month_name)
    if month is None:
        raise ParseError(f"Неизвестный месяц в date_start: {month_name}")

    hour_str, sep, minute_str = time_part.partition(":")
    if not sep:
        raise ParseError(f"Некорректное время в date_start: {time_part}")
    try:
        hour = int(hour_str)
        minute = int(minute_str)
    except ValueError as err:
        raise ParseError(f"Некорректное время в date_start: {time_part}") from err

    current = now if now is not None else datetime.now(TIMEZONE).replace(tzinfo=None)

    try:
        result = datetime(current.year, month, day, hour, minute)
    except ValueError as err:
        raise ParseError(f"Некорректная дата в date_start: {err}") from err

    if result < current:
        try:
            result = datetime(current.year + 1, month, day, hour, minute)
        except ValueError as err:
            raise ParseError(f"Некорректная дата в следующем году: {err}") from err

    return result
