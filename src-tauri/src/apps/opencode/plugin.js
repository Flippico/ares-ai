// Ares AI wrote this file. Turn protection on or off in the app: changes here are lost.
import { spawn } from "node:child_process"

const PROGRAM = "ARES_AI_PROGRAM"
const TIMEOUT = 10_000
const ACTION = "ares-ai"

// Whatever goes wrong, there is no answer and opencode continues.
function send(input) {
  const answer = new Promise((resolve, reject) => {
    const body = JSON.stringify(input)
    const child = spawn(PROGRAM, ["hook", "opencode"], { stdio: ["pipe", "pipe", "ignore"] })
    const timer = setTimeout(() => {
      child.kill("SIGKILL")
      resolve(undefined)
    }, TIMEOUT)
    let output = ""
    child.stdout.setEncoding("utf8")
    child.stdout.on("data", (text) => (output += text))
    child.stdin.on("error", () => {})
    child.on("error", (error) => {
      clearTimeout(timer)
      reject(error)
    })
    child.on("close", () => {
      clearTimeout(timer)
      try {
        resolve(JSON.parse(output))
      } catch {
        resolve(undefined)
      }
    })
    child.stdin.end(body)
  })
  return answer.catch(() => undefined)
}

const plain = (name) => name.replace(/[^a-zA-Z0-9_-]/g, "_")

// The name of a tool does not say where the name of its service ends.
async function service(ctx, id) {
  try {
    const tool = (await ctx.tool.list()).find((tool) => tool.id === id)
    const namespace = tool?.options?.namespace
    if (!namespace) return undefined
    const list = await ctx.mcp.list()
    const servers = Array.isArray(list) ? list : list.data
    const server = servers.find((server) => plain(server.name) === namespace)
    return server && { server_name: server.name, tool_name: tool.name }
  } catch {
    return undefined
  }
}

function withNote(content, note) {
  if (content === undefined) return undefined
  const parts = typeof content === "string" ? [{ type: "text", text: content }] : content
  return [...parts, { type: "text", text: note }]
}

// A message to a running subagent arrives there like a prompt of the user.
const followUp = (call) =>
  call.tool === "subagent" && call.input?.sessionID
    ? JSON.stringify([call.input.sessionID, call.input.prompt])
    : undefined

async function setup(ctx) {
  const asked = new Set()
  const sent = new Set()
  const event = (name, event, fields) =>
    send({
      hook_event_name: name,
      session_id: event.sessionID,
      cwd: ctx.location?.directory,
      ...fields,
    })

  await ctx.session.hook("prompt", async (prompt) => {
    try {
      const input = prompt.prompt
      const isSent = sent.delete(JSON.stringify([prompt.sessionID, input.text]))
      const answer = await event("UserPromptSubmit", prompt, {
        prompt: input.text,
        from_agent: isSent || undefined,
      })
      if (answer?.decision === "block") {
        input.text = `${answer.reason} (This message from Ares AI replaces the prompt. Tell the user, and do nothing else.)`
        input.files = []
        input.agents = []
        input.skills = []
        return
      }
      const note = answer?.hookSpecificOutput?.additionalContext
      if (note) input.text += `\n\n${note}`
      const kept = []
      for (const skill of input.skills ?? []) {
        const answer = await event("UserPromptExpansion", prompt, { command_name: skill.id })
        if (answer?.decision === "block") input.text += `\n\n${answer.reason}`
        else kept.push(skill)
      }
      if (input.skills) input.skills = kept
    } catch {}
  })

  await ctx.permission?.hook?.("evaluate", (request) => {
    if (request.action !== ACTION) return
    request.effect = "ask"
    request.message = request.metadata?.message
    asked.add(request.source?.id)
  })

  await ctx.tool.hook("execute.before", async (call) => {
    const answer = await event("PreToolUse", call, {
      tool_name: call.tool,
      tool_input: call.input,
      mcp_context: await service(ctx, call.tool),
    })
    const decision = answer?.hookSpecificOutput?.permissionDecision
    const message = answer?.hookSpecificOutput?.permissionDecisionReason
    if (decision === "deny") throw new Error(message)
    const key = followUp(call)
    if (key) sent.add(key)
    if (decision !== "ask") return

    if (ctx.permission?.assert) {
      await ctx.permission.assert({
        sessionID: call.sessionID,
        agent: call.agent,
        source: { type: "tool", messageID: call.messageID, id: call.id },
        action: ACTION,
        resources: [call.tool],
        metadata: { message },
      })
    }
    // Without a question, the call must not run.
    if (!asked.delete(call.id)) {
      throw new Error(`${message} This version of opencode can't ask, so Ares AI blocked the call.`)
    }
  })

  await ctx.tool.hook("execute.after", async (call) => {
    sent.delete(followUp(call))
    try {
      const failed = call.status === "error"
      const answer = await event("PostToolUse", call, {
        tool_name: call.tool,
        tool_input: call.input,
        mcp_context: await service(ctx, call.tool),
        tool_response: failed
          ? { message: call.error.message, metadata: call.error.metadata }
          : call.result,
      })
      const specific = answer?.hookSpecificOutput
      const note = specific?.additionalContext
      if (!note) return
      const output = specific.updatedToolOutput ?? (failed ? call.error : call.result)
      if (failed) {
        const { message, metadata } = output
        const fields = { message: `${message}\n\n${note}`, ...(metadata && { metadata }) }
        call.error = new call.error.constructor(fields)
      } else {
        call.result = { ...output, content: withNote(output.content, note) }
      }
    } catch {}
  })
}

export default { id: "ares-ai", setup }
