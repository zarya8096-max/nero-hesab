"""
Nero Hesab (نِرو حساب) — Zero-Dependency Python Agent SDK
Connect any custom AI agent, Telegram bot, n8n script, or local open-source LLM (Ollama/vLLM/LM Studio)
directly to Nero Hesab's REST API & Streamable HTTP MCP server.
"""

from __future__ import annotations

import json
import urllib.error
import urllib.parse
import urllib.request
from typing import Any, Dict, List, Optional


class NeroHesabError(RuntimeError):
    """Raised when Nero Hesab returns an HTTP or JSON-RPC error."""


class NeroHesabClient:
    def __init__(
        self,
        base_url: str = "http://127.0.0.1:4780",
        api_key: Optional[str] = None,
        agent_name: Optional[str] = "Python Agent SDK",
        timeout: int = 30,
    ) -> None:
        self.base_url = base_url.rstrip("/")
        self.api_key = api_key
        self.agent_name = agent_name
        self.timeout = timeout
        self._rpc_id = 0

    def _headers(self) -> Dict[str, str]:
        headers = {"Content-Type": "application/json", "Accept": "application/json"}
        if self.api_key:
            headers["Authorization"] = f"Bearer {self.api_key}"
        elif self.agent_name:
            headers["X-Agent-Name"] = self.agent_name
        return headers

    def _request(self, method: str, path: str, body: Any = None) -> Any:
        url = f"{self.base_url}{path}"
        data = json.dumps(body, ensure_ascii=False).encode("utf-8") if body is not None else None
        req = urllib.request.Request(url, data=data, headers=self._headers(), method=method)
        try:
            with urllib.request.urlopen(req, timeout=self.timeout) as resp:
                return json.loads(resp.read().decode("utf-8"))
        except urllib.error.HTTPError as exc:
            raw = exc.read().decode("utf-8", errors="replace")
            raise NeroHesabError(f"HTTP {exc.code}: {raw}") from exc

    # --- High-level REST helpers ---

    def health(self) -> Dict[str, Any]:
        return self._request("GET", "/api/v1/health")

    def get_overview(self) -> Dict[str, Any]:
        return self._request("GET", "/api/v1/overview")

    def get_bootstrap(self) -> Dict[str, Any]:
        return self._request("GET", "/api/v1/bootstrap")

    def get_insights(self) -> Dict[str, Any]:
        return self._request("GET", "/api/v1/insights")

    def simulate_forecast(
        self,
        months: int = 6,
        extra_monthly_income_irt: float = 0.0,
        expense_reduction_percent: float = 0.0,
        include_open_invoices: bool = True,
    ) -> Dict[str, Any]:
        return self._request(
            "POST",
            "/api/v1/forecast",
            {
                "months": months,
                "extra_monthly_income_irt": extra_monthly_income_irt,
                "expense_reduction_percent": expense_reduction_percent,
                "include_open_invoices": include_open_invoices,
            },
        )

    def parse_sms_bulk(self, text: str) -> List[Dict[str, Any]]:
        return self._request("POST", "/api/v1/nlp/parse-sms", {"text": text})

    def list_accounts(self) -> List[Dict[str, Any]]:
        return self._request("GET", "/api/v1/accounts")

    def list_transactions(self, **filters: Any) -> List[Dict[str, Any]]:
        qs = urllib.parse.urlencode({k: v for k, v in filters.items() if v is not None})
        return self._request("GET", f"/api/v1/transactions{f'?{qs}' if qs else ''}")

    def parse_persian(self, text: str) -> Dict[str, Any]:
        return self._request("POST", "/api/v1/nlp/parse", {"text": text})

    def record_transaction(
        self,
        kind: str,
        amount: float,
        account_id: str,
        title: str,
        category_id: Optional[str] = None,
        project_id: Optional[str] = None,
        notes: Optional[str] = None,
        reason: Optional[str] = None,
        occurred_at: Optional[str] = None,
    ) -> Dict[str, Any]:
        payload: Dict[str, Any] = {
            "kind": kind,
            "amount": amount,
            "account_id": account_id,
            "title": title,
        }
        for k, v in {
            "category_id": category_id,
            "project_id": project_id,
            "notes": notes,
            "reason": reason,
            "occurred_at": occurred_at,
        }.items():
            if v is not None:
                payload[k] = v
        return self._request("POST", "/api/v1/transactions", payload)

    # --- Native MCP Streamable HTTP JSON-RPC 2.0 ---

    def mcp_rpc(self, method: str, params: Optional[Dict[str, Any]] = None) -> Any:
        self._rpc_id += 1
        resp = self._request(
            "POST",
            "/mcp",
            {"jsonrpc": "2.0", "id": self._rpc_id, "method": method, "params": params or {}},
        )
        if "error" in resp:
            raise NeroHesabError(f"MCP Error: {resp['error']}")
        return resp["result"]

    def list_tools(self) -> List[Dict[str, Any]]:
        return self.mcp_rpc("tools/list")["tools"]

    def call_tool(self, name: str, arguments: Optional[Dict[str, Any]] = None) -> Any:
        result = self.mcp_rpc("tools/call", {"name": name, "arguments": arguments or {}})
        text = result["content"][0]["text"]
        if result.get("isError"):
            raise NeroHesabError(text)
        try:
            return json.loads(text)
        except json.JSONDecodeError:
            return text


if __name__ == "__main__":
    client = NeroHesabClient()
    print("Health:", client.health())
    ov = client.get_overview()
    print(f"Net Worth (IRT): {ov['total_net_worth_irt']:,.0f} | Date: {ov['current_jalali_date']}")
    print("Available MCP tools:", len(client.list_tools()))
