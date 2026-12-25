// Shows how a coding tool marks messages between agents. It saves tags, lengths and the names of
// fields, never the text. Use it only with made-up messages.
import { appendFileSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { text } from "node:stream/consumers"
import { fileURLToPath } from "node:url"

const FOLDER = process.env.ARES_HAND_TEST ?? "/tmp/ares-hand-test"
const RESULTS = join(FOLDER, "frames.jsonl")
const OWN = join(FOLDER, ".made-by-hook-frame")
const TAG = /<(\/?)([A-Za-z][\w-]{0,40})((?:\s[^<>\n]*)?)>/g
// The words of the test itself. Nothing else of a text is ever saved.
const MARKS = ["BLUE-REPORT-1", "BLUE-SESSION-2", "BLUE-TEAM-3", "GREEN-TASK-1", "GREEN-MESSAGE-2"]

const describe = (value) => ({
  characters: value.length,
  lines: value.split("\n").length,
  hasSpaces: /\s/.test(value),
  marks: MARKS.filter((mark) => value.includes(mark)),
})

function frame(value) {
  const parts = []
  let at = 0
  const addText = (end) => {
    if (end > at) parts.push(describe(value.slice(at, end)))
  }
  for (const tag of value.matchAll(TAG)) {
    addText(tag.index)
    const names = [...tag[3].matchAll(/([\w-]+)=/g)].map((found) => found[1])
    parts.push(`<${[tag[1] + tag[2], ...names].join(" ")}>`)
    at = tag.index + tag[0].length
  }
  addText(value.length)
  return parts
}

function shape(value) {
  if (typeof value === "string") return describe(value)
  if (Array.isArray(value)) return value.map(shape)
  if (value === null || typeof value !== "object") return typeof value
  return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, shape(item)]))
}

function skeleton(input) {
  const { hook_event_name, tool_name, tool_input, prompt } = input
  return {
    event: hook_event_name,
    fields: Object.keys(input),
    ...(prompt !== undefined && { prompt: typeof prompt === "string" ? frame(prompt) : shape(prompt) }),
    ...(tool_name && { tool: tool_name, input: shape(tool_input) }),
  }
}

function start(withTeams) {
  if (existsSync(FOLDER) && !existsSync(OWN)) throw new Error(`${FOLDER} belongs to something else`)
  const command = `'${process.execPath}' '${fileURLToPath(import.meta.url)}' save`
  const group = [{ hooks: [{ type: "command", command }] }]
  const hooks = { UserPromptSubmit: group, PreToolUse: group }
  const env = { CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS: withTeams ? "1" : "0" }
  const write = (folder, file, content) => {
    mkdirSync(join(FOLDER, folder), { recursive: true, mode: 0o700 })
    writeFileSync(join(FOLDER, folder, file), content)
  }
  write(".", ".made-by-hook-frame", "")
  write(".claude", "settings.json", JSON.stringify({ env, hooks }, null, 2))
  write(".codex", "hooks.json", JSON.stringify({ hooks }, null, 2))
  console.log(`Ready. Start the coding tool in ${FOLDER}`)
}

function remove() {
  if (!existsSync(OWN)) return console.log("Nothing to remove.")
  rmSync(FOLDER, { recursive: true })
  console.log(`Removed ${FOLDER}`)
}

async function save() {
  try {
    const input = JSON.parse(await text(process.stdin))
    appendFileSync(RESULTS, `${JSON.stringify(skeleton(input))}\n`, { mode: 0o600 })
  } catch {
    // A test must never disturb the coding tool.
  }
}

const show = () => console.log(existsSync(RESULTS) ? readFileSync(RESULTS, "utf8") : "Nothing saved yet.")

const commands = { start: () => start(process.argv[3] === "teams"), save, show, remove }
const command = commands[process.argv[2]]
if (command) await command()
else console.log("Use: node scripts/hook-frame.mjs start | start teams | show | remove")
