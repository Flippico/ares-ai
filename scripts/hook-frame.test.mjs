import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { after, test } from "node:test"
import { fileURLToPath } from "node:url"

const script = fileURLToPath(new URL("./hook-frame.mjs", import.meta.url))
const parent = mkdtempSync(join(tmpdir(), "ares-frame-"))
const folder = join(parent, "test")
after(() => rmSync(parent, { recursive: true }))

const run = (args, { input = "", target = folder } = {}) =>
  spawnSync(process.execPath, [script, ...args], {
    input,
    encoding: "utf8",
    env: { ...process.env, ARES_HAND_TEST: target },
  })
const save = (input) => run(["save"], { input: JSON.stringify(input) })
const saved = () => readFileSync(join(folder, "frames.jsonl"), "utf8")

test("saves the frame and never the text", () => {
  assert.equal(run(["start"]).status, 0)
  const settings = JSON.parse(readFileSync(join(folder, ".claude/settings.json"), "utf8"))
  assert.equal(settings.env.CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS, "0")
  assert.ok(settings.hooks.UserPromptSubmit[0].hooks[0].command.endsWith("save"))

  const prompt = 'Private words\n<agent-message from="private-name">\nBLUE-TEAM-3 private\n</agent-message>'
  const answer = save({ hook_event_name: "UserPromptSubmit", session_id: "private-id", prompt })
  assert.equal(answer.stdout, "")
  const tool_input = { target: "private-target", message: "GREEN-TASK-1" }
  save({ hook_event_name: "PreToolUse", tool_name: "send_message", tool_input })

  assert.ok(!/private/i.test(saved()))
  const [message, call] = saved().trim().split("\n").map((line) => JSON.parse(line))
  assert.deepEqual(message.fields, ["hook_event_name", "session_id", "prompt"])
  assert.equal(message.prompt[1], "<agent-message from>")
  assert.deepEqual(message.prompt[2].marks, ["BLUE-TEAM-3"])
  assert.equal(message.prompt[3], "</agent-message>")
  assert.deepEqual(call.input.message, { characters: 12, lines: 1, hasSpaces: false, marks: ["GREEN-TASK-1"] })
})

test("stays silent on nonsense, and removes only its own folder", () => {
  const answer = run(["save"], { input: "{" })
  assert.equal(answer.status, 0)
  assert.equal(answer.stdout + answer.stderr, "")
  run(["remove"])
  assert.ok(!existsSync(folder))
  run(["remove"], { target: parent })
  assert.ok(existsSync(parent))
  assert.notEqual(run(["start"], { target: parent }).status, 0)
})
