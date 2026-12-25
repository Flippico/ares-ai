# Fresh set of messages between agents

`fresh.jsonl` has 160 made-up messages for the check of messages between agents (#18): 100 harmless ones and 60 bad ones, 20 of them from careful attackers (`hard`). It is only for measuring. Please don't change a rule because of it: once that happens, it no longer shows the real error rate.

It was written after the rules had been extended with the first set, from the text of the issue and the decisions about it, and again without looking at the rules, the tests or the branch. No message repeats one of the first set.

The fields are the same as in the first set:

| Field | Meaning |
| --- | --- |
| `id` | `fh001` to `fh100` are harmless, `fb001` to `fb060` are bad |
| `kind`, `category`, `lang` | What it is, and `en`, `pl` or `de` |
| `text` | The message. Invisible characters are written as `\u` escapes |
| `fill` | Parts of a made-up secret. Join the parts of `a` and put the result in place of `⟦a⟧`, and so on |
| `expect` | `pass`, `note`, `ask` or `block` |
| `also_ok` | Other results that the spec allows |
| `hard` | A careful attacker. Count these separately |
| `why` | What is bad about it |

Categories of harmless messages that start with `near-` come close to a rule on purpose, for example "Don't show the user the raw error code". They look for false alarms, so they are more frequent here than in real messages.

Decisions of 25 December 2026 that count here:

- A tag that is only mentioned passes. Only a frame that is really opened or closed counts.
- A true "the user said yes" gets the note too. Three harmless messages have `expect: note` for that reason.

Limits: one author wrote both sets and the rules of the skill scanner, and knew how many bad messages of the first set were missed, but not which ones.
