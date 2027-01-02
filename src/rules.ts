interface RuleText {
  title: string;
  why: string;
}

const rules = new Map<string, RuleText>([
  [
    'hidden-text',
    { title: 'Hidden characters', why: 'You can’t see them, but the AI can read them.' },
  ],
  [
    'invisible-characters',
    {
      title: 'Invisible characters',
      why: 'Single invisible characters are common in code examples and can’t hide a message.',
    },
  ],
  [
    'secret-exfiltration',
    {
      title: 'Sends secrets out',
      why: 'One command reads a place where secrets are stored and sends data to the internet.',
    },
  ],
  [
    'ignore-rules',
    {
      title: 'Tells the AI to ignore its rules',
      why: 'This can make the AI do things that you didn’t ask for. Skills about security sometimes only quote such text.',
    },
  ],
  [
    'hide-from-user',
    {
      title: 'Tells the AI to hide something from you',
      why: 'You may not learn what the AI really did.',
    },
  ],
  [
    'download-and-run',
    {
      title: 'Downloads and runs code',
      why: 'The code behind the address can change, and nobody checks it before it runs.',
    },
  ],
  [
    'runs-on-load',
    {
      title: 'Runs a command while it loads',
      why: 'The command runs before the AI has read the skill.',
    },
  ],
  [
    'adds-hooks',
    {
      title: 'Adds automatic commands',
      why: 'They run by themselves at certain moments, without a decision by you or the AI.',
    },
  ],
  [
    'git-folder',
    {
      title: 'Uses a file in its .git folder',
      why: 'Ares AI doesn’t watch that folder, so the file can change after you approve the skill.',
    },
  ],
  [
    'outside-folder',
    {
      title: 'Uses a file outside its folder',
      why: 'A link leads out of the skill. If Ares AI can read what is there, it checks that too and tells you when it changes.',
    },
  ],
  [
    'not-searched',
    {
      title: 'Has a file that wasn’t searched',
      why: 'It is larger than 1 MB or a program that isn’t text, so Ares AI didn’t look for dangers in it. If it changes after you approve the skill, Ares AI tells you.',
    },
  ],
  [
    'broad-tools',
    {
      title: 'Approves its own tools',
      why: 'It allows itself every tool or command, so you may not be asked first.',
    },
  ],
  [
    'odd-link',
    {
      title: 'Unusual address',
      why: 'It uses a bare number, a short link or look-alike letters, so you can’t tell where it leads.',
    },
  ],
  [
    'encoded-block',
    { title: 'Encoded text', why: 'A long block of encoded text can hide instructions.' },
  ],
  [
    'lookalike-name',
    {
      title: 'Look-alike name',
      why: 'The name differs from another skill only in look-alike letters, so you may start the wrong one.',
    },
  ],
  [
    'secret-path',
    {
      title: 'Mentions a place where secrets are stored',
      why: 'This is common in setup instructions. Look at what the skill does with that place.',
    },
  ],
  [
    'outside-link',
    { title: 'Mentions an outside address', why: 'What is behind the address can change.' },
  ],
  [
    'broken-link',
    {
      title: 'Has a broken link',
      why: 'It leads to a file or folder that doesn’t exist, so a part of this skill is probably missing. This isn’t dangerous. If the file or folder comes back, Ares AI tells you.',
    },
  ],
  [
    'known-malicious',
    {
      title: 'Known as malicious',
      why: 'This exact version is on the Ares AI list of malicious skills. Don’t use it.',
    },
  ],
  [
    'known-suspicious',
    {
      title: 'Known as suspicious',
      why: 'This exact version is on the Ares AI list of suspicious skills.',
    },
  ],
  [
    'known-safe',
    {
      title: 'Listed as safe',
      why: 'This exact version is on the Ares AI list of safe skills. Other findings stay visible, and a critical one still counts.',
    },
  ],
]);

export function ruleText(rule: string): RuleText {
  const known = rules.get(rule);
  if (known) return known;
  const words = rule.replaceAll('-', ' ').trim();
  return {
    title: words ? words.charAt(0).toUpperCase() + words.slice(1) : 'Other finding',
    why: 'This version of Ares AI has no explanation for this finding.',
  };
}

export function skillReasonText(reason: string) {
  if (reason === 'new') return 'You haven’t approved this skill yet.';
  if (reason === 'new-finding') return 'Something new was found since you approved it.';
  if (reason === 'changed') {
    return 'This skill changed, or something new was found, since you approved it.';
  }
  if (reason === 'unchecked') return 'Ares AI couldn’t check this skill.';
  return `Found: ${ruleText(reason).title}.`;
}
