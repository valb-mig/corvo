import json
import sys

state = {"model": "opus", "effort": "high"}
images = "--images" in sys.argv
loads = "--no-load" not in sys.argv
forks = "--no-fork" not in sys.argv
commands = "--commands" in sys.argv
sessions = 0
known = set()
modes = {}
terminals = False


def send(msg):
    msg["jsonrpc"] = "2.0"
    sys.stdout.write(json.dumps(msg) + "\n")
    sys.stdout.flush()


def read():
    line = sys.stdin.readline()
    return json.loads(line) if line else None


def config():
    return [
        {
            "id": "model",
            "name": "Model",
            "category": "model",
            "type": "select",
            "currentValue": state["model"],
            "options": [{"value": "opus", "name": "Opus"}, {"value": "sonnet", "name": "Sonnet"}],
        },
        {
            "id": "effort",
            "name": "Effort",
            "category": "thought_level",
            "type": "select",
            "currentValue": state["effort"],
            "options": [{"value": "low", "name": "low"}, {"value": "high", "name": "high"}],
        },
    ]


MODES = {
    "currentModeId": "default",
    "availableModes": [
        {"id": "default", "name": "Default"},
        {"id": "bypassPermissions", "name": "Bypass Permissions"},
        {"id": "plan", "name": "Plan"},
    ],
}


def update(session, body):
    send({"method": "session/update", "params": {"sessionId": session, "update": body}})


def prompt(id, params):
    session = params["sessionId"]
    if session not in known:
        send({"id": id, "error": {"code": -32002, "message": "Resource not found", "data": {"sessionId": session}}})
        return
    blocks = params["prompt"]
    text = " ".join(block["text"] for block in blocks if block["type"] == "text")
    if "overload" in text:
        send({"id": id, "error": {"code": -32603, "message": "Internal error", "data": "the model is overloaded"}})
        return
    if "evict" in text:
        known.discard(session)
    for block in blocks:
        if block["type"] == "image":
            text += " [%s %d]" % (block["mimeType"], len(block["data"]))
    said = "echo (plan): " if modes.get(session) == "plan" else "echo: "
    update(session, {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": said + text}})
    if "ask" in text:
        update(session, {
            "sessionUpdate": "tool_call",
            "toolCallId": "t1",
            "title": "Edit a.rs",
            "kind": "edit",
            "status": "pending",
            "locations": [{"path": "/p/a.rs"}],
            "content": [{"type": "diff", "path": "/p/a.rs", "oldText": "a\n", "newText": "b\n"}],
        })
        send({
            "id": "perm-1",
            "method": "session/request_permission",
            "params": {
                "sessionId": session,
                "toolCall": {"toolCallId": "t1"},
                "options": [
                    {"optionId": "yes", "name": "Allow", "kind": "allow_once"},
                    {"optionId": "no", "name": "Reject", "kind": "reject_once"},
                ],
            },
        })
        while True:
            answer = read()
            if answer is None:
                return
            if answer.get("id") == "perm-1":
                break
        outcome = answer["result"]["outcome"]
        done = outcome.get("outcome") == "selected" and outcome.get("optionId") == "yes"
        update(session, {"sessionUpdate": "tool_call_update", "toolCallId": "t1", "status": "completed" if done else "failed"})
    if "run" in text:
        update(session, {
            "sessionUpdate": "tool_call",
            "toolCallId": "t2",
            "title": "`cargo test`",
            "kind": "execute",
            "status": "completed",
            "rawInput": {"command": "cargo test"},
            "content": [{"type": "content", "content": {"type": "text", "text": "test result: ok"}}],
        })
    if "background" in text and terminals:
        terminal = {"terminal_id": "t3"}
        update(session, {
            "sessionUpdate": "tool_call",
            "toolCallId": "t3",
            "title": "cargo build",
            "kind": "execute",
            "status": "pending",
            "rawInput": {"command": "cargo build", "run_in_background": True},
            "_meta": {"terminal_info": terminal},
        })
        output = dict(terminal, data="Command running in background with ID: b1")
        update(session, {"sessionUpdate": "tool_call_update", "toolCallId": "t3", "_meta": {"terminal_output": output}})
        update(session, {"sessionUpdate": "tool_call_update", "toolCallId": "t3", "status": "completed", "content": [{"type": "terminal", "terminalId": "t3"}]})
        send({"id": id, "result": {"stopReason": "end_turn"}})
        exit = dict(terminal, exit_code=None, signal=None)
        update(session, {"sessionUpdate": "tool_call_update", "toolCallId": "t3", "_meta": {"terminal_exit": exit}})
        update(session, {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "build done"}})
        update(session, {"sessionUpdate": "usage_update", "used": 1000, "size": 200000, "cost": {"amount": 0.01, "currency": "USD"}})
        return
    send({"id": id, "result": {"stopReason": "end_turn"}})


while True:
    msg = read()
    if msg is None:
        break
    method = msg.get("method")
    id = msg.get("id")
    params = msg.get("params") or {}
    if method == "initialize":
        terminals = ((params.get("clientCapabilities") or {}).get("_meta") or {}).get("terminal_output") is True
        can = {"loadSession": loads, "promptCapabilities": {"image": images}}
        if forks:
            can["sessionCapabilities"] = {"fork": {}}
        send({"id": id, "result": {"protocolVersion": 1, "agentCapabilities": can}})
    elif method == "session/new":
        sessions += 1
        known.add("s%d" % sessions)
        send({"id": id, "result": {"sessionId": "s%d" % sessions, "configOptions": config(), "modes": MODES}})
        if commands:
            update("s%d" % sessions, {"sessionUpdate": "available_commands_update", "availableCommands": [
                {"name": "compact", "description": "Clear the history but keep a summary", "input": {"hint": "instructions"}},
                {"name": "init", "description": "Write a CLAUDE.md"},
            ]})
    elif method == "session/fork":
        sessions += 1
        fork = "f%d" % sessions
        known.add(fork)
        send({"id": id, "result": {"sessionId": fork, "configOptions": config(), "modes": MODES}})
    elif method == "session/load":
        if params["sessionId"] == "lost":
            send({"id": id, "error": {"code": -32000, "message": "no such session"}})
        else:
            known.add(params["sessionId"])
            update(params["sessionId"], {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "old"}})
            send({"id": id, "result": {"configOptions": config()}})
    elif method == "session/set_config_option":
        state[params["configId"]] = params["value"]
        send({"id": id, "result": {"configOptions": config()}})
    elif method == "session/set_mode":
        modes[params["sessionId"]] = params["modeId"]
        send({"id": id, "result": {}})
    elif method == "session/prompt":
        prompt(id, params)
    elif id is not None and method is not None:
        send({"id": id, "error": {"code": -32601, "message": "unknown"}})
