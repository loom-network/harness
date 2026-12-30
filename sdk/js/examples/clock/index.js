import { command } from "harness";

command("clock").executes((event, feedback) => {
  feedback.notice("Server time " + new Date(event.now * 1000).toISOString());
  return 1;
});
