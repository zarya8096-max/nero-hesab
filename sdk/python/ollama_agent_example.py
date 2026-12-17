"""
Example: Connect a local open-source LLM (Ollama — e.g. qwen2.5:7b) directly to Nero Hesab!
Run: python3 ollama_agent_example.py "امروز ۳۵۰ هزار تومن کافه از بلوبانک خرج کردم ثبتش کن"
"""

import json
import sys
import urllib.request
from nero_hesab_sdk import NeroHesabClient

OLLAMA_URL = "http://127.0.0.1:11434/v1/chat/completions"
MODEL = "qwen2.5:7b"


def run_local_agent(user_prompt: str, api_key: str | None = None) -> None:
    hesab = NeroHesabClient(api_key=api_key, agent_name="Local Ollama Qwen Agent")
    mcp_tools = hesab.list_tools()
    openai_tools = [
        {
            "type": "function",
            "function": {
                "name": t["name"],
                "description": t["description"],
                "parameters": t["inputSchema"],
            },
        }
        for t in mcp_tools
    ]

    messages = [
        {
            "role": "system",
            "content": "تو یک ایجنت هوشمند حسابداری فارسی متصل به نِرو حساب هستی. همیشه قبل از پاسخ از ابزارها استفاده کن.",
        },
        {"role": "user", "content": user_prompt},
    ]

    for _ in range(5):
        req = urllib.request.Request(
            OLLAMA_URL,
            data=json.dumps(
                {"model": MODEL, "messages": messages, "tools": openai_tools, "temperature": 0.1}
            ).encode("utf-8"),
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        with urllib.request.urlopen(req, timeout=60) as resp:
            data = json.loads(resp.read().decode("utf-8"))

        msg = data["choices"][0]["message"]
        if msg.get("tool_calls"):
            messages.append(msg)
            for tc in msg["tool_calls"]:
                fn = tc["function"]["name"]
                args = json.loads(tc["function"].get("arguments") or "{}")
                print(f"🔧 Calling tool: {fn}({args})")
                result = hesab.call_tool(fn, args)
                messages.append(
                    {"role": "tool", "tool_call_id": tc["id"], "content": json.dumps(result, ensure_ascii=False)}
                )
        else:
            print("\n🤖 پاسخ ایجنت:\n" + (msg.get("content") or ""))
            return


if __name__ == "__main__":
    prompt = " ".join(sys.argv[1:]) or "وضعیت مالی این ماه من چطوره؟"
    run_local_agent(prompt)
