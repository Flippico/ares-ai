const clock = new Intl.DateTimeFormat(undefined, { timeStyle: 'short' });
const day = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' });
const dayAndYear = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium' });

function daysAgo(at: number) {
  const start = (time: Date) => new Date(time.getFullYear(), time.getMonth(), time.getDate());
  const today = start(new Date()).getTime();
  return Math.round((today - start(new Date(at)).getTime()) / 86_400_000);
}

function dateOf(at: number) {
  const isThisYear = new Date(at).getFullYear() === new Date().getFullYear();
  return (isThisYear ? day : dayAndYear).format(at);
}

// "9:30 AM", "Yesterday" or "Dec 23".
export function shortTime(at: number) {
  const days = daysAgo(at);
  if (days === 0) return clock.format(at);
  return days === 1 ? 'Yesterday' : dateOf(at);
}

// "Today at 9:30 AM".
export function longTime(at: number) {
  const days = daysAgo(at);
  const date = days === 0 ? 'Today' : days === 1 ? 'Yesterday' : dateOf(at);
  return `${date} at ${clock.format(at)}`;
}

// "Dec 23, 2026" and "Dec 23".
export const mediumDate = (at: number) => dayAndYear.format(at);
export const shortDate = (at: number) => day.format(at);

// "Dec 23, 2026 at 9:30 AM".
export const dateAndTime = (at: number) => `${dayAndYear.format(at)} at ${clock.format(at)}`;

// `longTime` inside a sentence: "today at 9:30 AM".
export const longTimeInText = (at: number) =>
  longTime(at).replace(/^(Today|Yesterday)/, (word) => word.toLowerCase());

// "last at 9:30 AM", "last yesterday" or "last on Dec 23".
export function lastTime(at: number) {
  const days = daysAgo(at);
  if (days === 0) return `last at ${clock.format(at)}`;
  return days === 1 ? 'last yesterday' : `last on ${dateOf(at)}`;
}
