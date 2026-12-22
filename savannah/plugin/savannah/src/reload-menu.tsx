import type { ViewContext } from "ardia/ui";
import { active } from "ardia/tabs";
import { useControls } from "./controls.tsx";
import { reloads, watchMenu } from "./reload.ts";
import { intervals } from "./reloads.ts";

export default function ReloadMenu(_props: {}, cx: ViewContext<{}>) {
  const { Choice, onKeyDown } = useControls(cx);
  watchMenu(() => cx.notify());
  const tab = active();
  if (!tab || !/^(https?|file):/.test(tab.url)) return null;
  return (
    <div onKeyDown={onKeyDown} class="flex flex-col gap-1 p-2">
      <div class="text-[13px] text-foreground">Reload Every</div>
      <Choice options={intervals} value={String(reloads.minutes(tab.id) ?? "off")} onChange={(value) => {
        reloads.set(tab.id, value === "off" ? null : Number(value));
        cx.notify();
      }} />
    </div>
  );
}
