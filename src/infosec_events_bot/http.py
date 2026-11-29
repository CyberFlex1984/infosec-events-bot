"""HTTP-клиент для парсеров (аналог reqwest::Client)."""

from __future__ import annotations

from dataclasses import dataclass

from aiohttp import ClientSession, ClientTimeout, DummyCookieJar, TCPConnector
from multidict import CIMultiDictProxy

from .exceptions import ParseError


@dataclass
class Response:
    """Упрощённый HTTP-ответ (аналог reqwest::Response)."""

    url: str
    status: int
    headers: CIMultiDictProxy[str]
    text: str

    def raise_for_status(self) -> None:
        if self.status >= 400:
            raise ParseError(f"HTTP {self.status} при запросе {self.url}")


class HttpClient:
    """Асинхронный GET-клиент для парсеров.

    - Cookie jar отключён (DummyCookieJar): куки передаются вручную заголовками,
      как в reqwest, где cookie store по умолчанию выключен;
    - проверка TLS-сертификатов отключена (аналог danger_accept_invalid_certs(true));
    - опциональный HTTP/HTTPS-прокси (аналог reqwest::Proxy::all).
    """

    def __init__(
        self,
        user_agent: str,
        proxy_url: str | None = None,
        *,
        timeout: float = 60.0,
        verify_ssl: bool = False,
    ) -> None:
        self._user_agent = user_agent
        self._proxy = proxy_url
        self._timeout = ClientTimeout(total=timeout)
        self._ssl: bool | None = None if verify_ssl else False
        self._session: ClientSession | None = None

    async def get(self, url: str, headers: dict[str, str] | None = None) -> Response:
        session = await self._ensure_session()
        async with session.get(url, headers=headers, proxy=self._proxy, ssl=self._ssl) as resp:
            body = await resp.text()
            return Response(url=url, status=resp.status, headers=resp.headers, text=body)

    async def _ensure_session(self) -> ClientSession:
        if self._session is None or self._session.closed:
            connector = TCPConnector(ssl=self._ssl)
            self._session = ClientSession(
                connector=connector,
                cookie_jar=DummyCookieJar(),
                timeout=self._timeout,
                headers={"User-Agent": self._user_agent},
            )
        return self._session

    async def aclose(self) -> None:
        if self._session is not None and not self._session.closed:
            await self._session.close()
