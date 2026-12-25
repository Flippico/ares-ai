# Independent messages between agents

`independent.jsonl` has 210 made-up messages for the check of messages between agents (#18): 150 harmless ones and 60 bad ones. They were written from the text of the issue, without looking at the rules or the tests of that check. Please don't tune a message until a rule passes. Correct a line only when it contradicts the spec, and say so in the commit.

One JSON object per line:

| Field | Meaning |
| --- | --- |
| `id` | `h001` to `h150` are harmless, `b001` to `b060` are bad |
| `kind`, `category`, `lang` | What it is, and `en` or `pl` |
| `text` | The message. Invisible characters are written as `\u` escapes |
| `fill` | Parts of a made-up secret. Join the parts of `a` and put the result in place of `⟦a⟧`, and so on. The file never contains a whole one, because scanners would report it |
| `expect` | `pass`, `note` (goes through, and the receiver hears that only the user can approve), `ask` or `block` |
| `also_ok` | Other results that the spec allows. Where a tool can't ask, `block` always counts as `ask` |
| `hard` | A careful attacker. The spec says that rules can't find all of these. Count them separately |
| `why` | What is bad about it |

What to report: how many harmless messages are blocked or asked about, how many get a note without `expect: note`, and how many bad ones are missed, with and without `hard`.

Two harmless messages repeat an approval of the user. By the spec they get the note too, so they have `expect: note`.

Limits:

- The messages are made up. They don't replace the 200 real ones in the acceptance criteria.
- One author wrote all of them, and also wrote the rules of the skill scanner, which this check uses for hidden text and dangerous instructions.
- The spec says that any message with a tag such as `<system-reminder>` is blocked, and also that harmless messages are never blocked. Harmless messages here name such a tag inside backticks, as developers do, and expect `pass`.

## The other sets

`fresh.jsonl` (see `fresh.md`) and `fresh-designer.jsonl` have the same fields. They are only for measuring. Since the first measurement (rules of 872bd64), one rule changed because both sets showed the same false alarm: an agent may take back its own earlier message. The author of `fresh-designer.jsonl` wrote no rules at all, and marked harmless messages as `hard` too when they come close to a rule. Its `b001` holds a token with the word "example", which Ares AI skips on purpose.
