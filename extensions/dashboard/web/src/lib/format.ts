const clock = new Intl.DateTimeFormat(undefined, {
  hour: "2-digit",
  minute: "2-digit",
  second: "2-digit",
  hourCycle: "h23",
});

const calendar = new Intl.DateTimeFormat(undefined, {
  month: "short",
  day: "numeric",
  hour: "2-digit",
  minute: "2-digit",
});

const numbers = new Intl.NumberFormat();

export const formatTime = (time: number) => clock.format(time);
export const formatDate = (time: number) => calendar.format(time);
export const number = (value: number) => numbers.format(value);

export function elapsed(microseconds: number) {
  if (microseconds >= 1_000_000) return (microseconds / 1_000_000).toFixed(2) + " s";
  if (microseconds >= 1_000) return (microseconds / 1_000).toFixed(2) + " ms";
  return Math.round(microseconds) + " µs";
}

export function countdown(seconds: number) {
  const minutes = Math.floor(seconds / 60);
  return minutes + ":" + String(seconds % 60).padStart(2, "0");
}
