import assert from "node:assert/strict"
import { chmod, mkdtemp, readFile, rm, writeFile } from "node:fs/promises"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { after, beforeEach, test } from "node:test"
import { pathToFileURL } from "node:url"

const folder = await mkdtemp(join(tmpdir(), "ares-plugin-"))
const program = join(folder, "ares-ai")
await writeFile(program, `#!/bin/sh\ncat >> "$0.in"\necho >> "$0.in"\ncat "$0.out"\n`)
await chmod(program, 0o755)
const source = await readFile(new URL("./plugin.js", import.meta.url), "utf8")
const file = join(folder, "plugin.mjs")
await writeFile(file, source.replace('"ARES_AI_PROGRAM"', JSON.stringify(program)))
const { default: plugin } = await import(pathToFileURL(file).href)

after(() => rm(folder, { recursive: true }))

const answer = (value) => writeFile(`${program}.out`, value === undefined ? "" : JSON.stringify(value))
const sent = async () => {
  const lines = (await readFile(`${program}.in`, "utf8")).trim().split("\n")
  return lines.map((line) => JSON.parse(line))
}

beforeEach(() => writeFile(`${program}.in`, ""))

class ToolError extends Error {
  constructor({ message, metadata }) {
    super(message)
    this.metadata = metadata
  }
}

async function start(assertPermission) {
  const hooks = {}
  const hook = async (name, callback) => {
    hooks[name] = callback
  }
  await plugin.setup({
    location: { directory: "/work" },
    session: { hook },
    tool: {
      hook,
      list: async () => [
        { id: "shell", name: "shell" },
        { id: "my_db_query", name: "query", options: { namespace: "my_db" } },
      ],
    },
    mcp: { list: async () => ({ data: [{ name: "my db" }] }) },
    permission: { hook, assert: assertPermission && ((request) => assertPermission(request, hooks)) },
  })
  return hooks
}

const call = (fields) => ({ tool: "shell", sessionID: "s", agent: "a", messageID: "m", id: "1", ...fields })
const decide = (permissionDecision) =>
  answer({ hookSpecificOutput: { permissionDecision, permissionDecisionReason: "why" } })

test("describes a call and lets it run without an answer", async () => {
  await answer(undefined)
  const hooks = await start()
  await hooks["execute.before"](call({ input: { command: "ls" } }))
  await hooks["execute.before"](call({ tool: "my_db_query", input: {} }))
  const [shell, query] = await sent()
  assert.equal(shell.hook_event_name, "PreToolUse")
  assert.equal(shell.cwd, "/work")
  assert.equal(shell.session_id, "s")
  assert.deepEqual(shell.tool_input, { command: "ls" })
  assert.equal(shell.mcp_context, undefined)
  assert.deepEqual(query.mcp_context, { server_name: "my db", tool_name: "query" })
})

test("blocks a call", async () => {
  await decide("deny")
  const hooks = await start()
  await assert.rejects(hooks["execute.before"](call({ input: {} })), { message: "why" })
})

test("asks the user, and runs only after a question", async () => {
  await decide("ask")
  const input = call({ input: {} })
  const asks = async (request, hooks) => {
    const evaluation = { ...request, effect: "allow" }
    hooks.evaluate(evaluation)
    assert.equal(evaluation.effect, "ask")
    assert.equal(evaluation.message, "why")
  }
  await (await start(asks))["execute.before"](input)

  const refuses = async () => {
    throw new Error("declined")
  }
  const refused = (await start(refuses))["execute.before"](input)
  await assert.rejects(refused, { message: "declined" })
  const silent = (await start(async () => {}))["execute.before"](input)
  await assert.rejects(silent, /can't ask/)
  await assert.rejects((await start())["execute.before"](input), /can't ask/)
})

test("replaces a result and an error", async () => {
  const hooks = await start()
  const content = [{ type: "text", text: "masked" }]
  const reply = (updatedToolOutput) =>
    answer({ hookSpecificOutput: { updatedToolOutput, additionalContext: "note" } })
  await reply({ output: "masked", content })
  const done = call({ input: {}, status: "completed", result: { output: "secret" } })
  await hooks["execute.after"](done)
  assert.equal(done.result.output, "masked")
  assert.deepEqual(done.result.content, [...content, { type: "text", text: "note" }])

  await reply({ message: "masked" })
  const failed = call({ input: {}, status: "error", error: new ToolError({ message: "secret" }) })
  await hooks["execute.after"](failed)
  assert.ok(failed.error instanceof ToolError)
  assert.equal(failed.error.message, "masked\n\nnote")
})

test("replaces a blocked prompt and leaves out a blocked skill", async () => {
  const hooks = await start()
  await answer({ decision: "block", reason: "why" })
  const event = { sessionID: "s", prompt: { text: "secret", files: [{ uri: "x" }] } }
  await hooks.prompt(event)
  assert.ok(event.prompt.text.startsWith("why") && !event.prompt.text.includes("secret"))
  assert.deepEqual(event.prompt.files, [])

  await answer({ systemMessage: "a warning" })
  const warned = { sessionID: "s", prompt: { text: "hello", skills: [{ id: "deploy" }] } }
  await hooks.prompt(warned)
  assert.deepEqual(warned.prompt, { text: "hello", skills: [{ id: "deploy" }] })
  assert.equal((await sent()).at(-1).command_name, "deploy")
})

test("adds a note without changing the text before it", async () => {
  const hooks = await start()
  await answer({ hookSpecificOutput: { additionalContext: "note" } })
  const task = { sessionID: "s", prompt: { text: "a task" } }
  await hooks.prompt(task)
  assert.equal(task.prompt.text, "a task\n\nnote")

  const content = [{ type: "text", text: "done" }]
  const done = call({ tool: "subagent", input: {}, status: "completed", result: { output: "done", content } })
  await hooks["execute.after"](done)
  assert.equal(done.result.output, "done")
  assert.deepEqual(done.result.content, [...content, { type: "text", text: "note" }])
})

test("marks a message to a running subagent, once", async () => {
  await answer(undefined)
  const hooks = await start()
  await hooks["execute.before"](call({ tool: "subagent", input: { sessionID: "child", prompt: "go on" } }))
  const event = () => ({ sessionID: "child", prompt: { text: "go on" } })
  await hooks.prompt({ ...event(), sessionID: "other" })
  await hooks.prompt(event())
  await hooks.prompt(event())
  const prompts = (await sent()).filter((input) => input.hook_event_name === "UserPromptSubmit")
  assert.deepEqual(prompts.map((input) => input.from_agent), [undefined, true, undefined])
})

test("continues when Ares AI is gone or answers nonsense", async () => {
  const hooks = await start()
  await writeFile(`${program}.out`, "{")
  await hooks["execute.before"](call({ input: {} }))
  await chmod(program, 0o644)
  await hooks["execute.before"](call({ input: {} }))
  await chmod(program, 0o755)
})
