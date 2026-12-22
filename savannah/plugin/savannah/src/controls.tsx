/** The rows and controls of Ardia's own Settings, at its sizes (`crates/ardia-ui/src/primitives`). */
import type { ViewContext } from "ardia/ui";
import { keyboard } from "./keyboard.ts";
import { PICTURE } from "./pictures.ts";
import { isDark } from "ardia/theme";
import { Canvas } from "ardia/widgets";

/** The form colours plugins get no token for. */
function form() {
  return isDark()
    ? { accent: "#0a84ff", off: "#ffffff24", edge: "#ffffff0b", control: "#ffffff1a", chosen: "#ffffff2e", rim: "#ffffff1f" }
    : { accent: "#007aff", off: "#00000017", edge: "#0000000d", control: "#ffffff", chosen: "#ffffff", rim: "#00000024" };
}

const filled = (children: any) => (Array.isArray(children) ? children.flat() : [children]).filter(Boolean);

export function Group(props: { title: string; detail?: string; children?: any }) {
  return (
    <div class="flex flex-col">
      <div class="flex flex-col mt-6 mb-2 px-[13px]">
        <div class="text-[13px] leading-[16px] font-semibold text-foreground">{props.title}</div>
        {props.detail ? <div class="mt-[2px] text-[11px] leading-[14px] text-muted">{props.detail}</div> : null}
      </div>
      <div class={`flex flex-col rounded-[12px] overflow-hidden border border-[${form().edge}] bg-subtle`}>
        {filled(props.children).map((row, index) => (
          <div class="flex flex-col">
            {index > 0 ? <div class="h-[1px] mx-[12px] bg-border" /> : null}
            {row}
          </div>
        ))}
      </div>
    </div>
  );
}

export function Row(props: { title: string; detail?: string; off?: boolean; children?: any }) {
  return (
    <div class={`flex flex-row items-center gap-3 min-h-[40px] px-3 py-2 ${props.off ? "opacity-[0.45]" : ""}`}>
      <div class="flex flex-col flex-1 min-w-0">
        <div class="text-[13px] leading-[16px] text-foreground">{props.title}</div>
        {props.detail ? <div class="mt-[2px] text-[11px] leading-[14px] text-muted">{props.detail}</div> : null}
      </div>
      {props.children}
    </div>
  );
}

const TRACK = { width: 146, height: 20, knob: 16 };

export function useControls(cx: ViewContext<{}>) {
  const { bind, clear, onKeyDown } = keyboard(...cx.useState(-1));

  function Switch(props: { on: boolean; off?: boolean; onChange: (on: boolean) => void }) {
    const ring = bind(props.off, (key) => {
      if (key === "enter" || key === "space") props.onChange(!props.on);
      if (key === "left" || key === "right") props.onChange(key === "right");
    });
    const { accent, off } = form();
    return (
      <div
        class={`${ring} relative shrink-0 w-[43.5px] h-[20px] rounded-full bg-[${props.on ? accent : off}]`}
        onClick={props.off ? undefined : () => props.onChange(!props.on)}
      >
        <div
          class={`absolute top-[2px] left-[${props.on ? 15.5 : 2}px] w-[26px] h-[16px] rounded-full bg-white border-[0.5px] border-[#0000001f]`}
        />
      </div>
    );
  }

  /** `value` and what it gives back run from 0 to 1. */
  function Slider(props: { value: number; label: string; off?: boolean; onChange: (value: number) => void }) {
    const { accent, off } = form();
    const ring = bind(props.off, (key) => {
      if (key === "left" || key === "right")
        props.onChange(Math.max(0, Math.min(1, props.value + (key === "left" ? -1 : 1) / 16)));
    });
    const room = TRACK.width - TRACK.knob;
    const x = TRACK.knob / 2 + props.value * room;
    const middle = TRACK.height / 2;
    const bar = { type: "roundedRect" as const, x: TRACK.knob / 2, y: middle - 2, h: 4, radius: 2 };
    const slide = (at: { x: number; pressed: boolean }) => {
      if (at.pressed && !props.off) props.onChange(Math.min(1, Math.max(0, (at.x - TRACK.knob / 2) / room)));
    };
    return (
      <div class={`flex flex-row items-center gap-[15px] shrink-0 ${ring}`}>
        <Canvas
          class={`w-[${TRACK.width}px] h-[${TRACK.height}px]`}
          commands={[
            { ...bar, w: room, fill: off },
            { ...bar, w: props.value * room, fill: accent },
            { type: "circle", cx: x, cy: middle + 0.5, r: TRACK.knob / 2 - 0.5, fill: "#00000026" },
            { type: "circle", cx: x, cy: middle, r: TRACK.knob / 2 - 0.5, fill: "#ffffff", stroke: "#0000001f", width: 0.5 },
          ]}
          onPointerDown={slide}
          onPointerMove={slide}
        />
        <div class="w-[40px] text-right text-[12px] leading-[15px] text-muted">{props.label}</div>
      </div>
    );
  }

  function Choice<T extends string>(props: {
    options: readonly (readonly [T, string])[];
    value: T;
    off?: boolean;
    onChange: (value: T) => void;
  }) {
    const ring = bind(props.off, (key) => {
      const index = props.options.findIndex(([value]) => value === props.value);
      const next = props.options[index + (key === "left" ? -1 : 1)];
      if (next && (key === "left" || key === "right")) props.onChange(next[0]);
    });
    const { chosen, edge, rim } = form();
    return (
      <div class={`flex flex-row shrink-0 p-[2px] rounded-[8px] bg-subtle ${ring || `border-[0.5px] border-[${edge}]`}`}>
        {props.options.map(([value, name]) => {
          const face = value === props.value
            ? `bg-[${chosen}] border-[${rim}] text-foreground`
            : "border-transparent text-muted hover:bg-surface-hover";
          return (
            <div
              class={`flex items-center justify-center h-[24px] px-2 rounded-[6px] border-[0.5px] text-[13px] leading-[16px] ${face}`}
              onClick={props.off ? undefined : () => props.onChange(value)}
            >
              {name}
            </div>
          );
        })}
      </div>
    );
  }

  /** As `Choice`, with any number of them on. */
  function Several<T extends string>(props: {
    options: readonly (readonly [T, string])[];
    values: readonly T[];
    off?: boolean;
    onChange: (value: T, on: boolean) => void;
  }) {
    const { accent, control } = form();
    return (
      <div class="flex flex-row shrink-0 gap-[6px]">
        {props.options.map(([value, name]) => {
          const on = props.values.includes(value);
          const toggle = () => props.onChange(value, !on);
          const ring = bind(props.off, (key) => {
            if (key === "enter" || key === "space") toggle();
          });
          const face = on ? `bg-[${accent}] text-white` : `bg-[${control}] text-muted hover:bg-surface-hover`;
          return (
            <div
              class={`flex items-center justify-center h-[24px] px-[10px] rounded-full text-[12px] leading-[15px] ${face} ${ring}`}
              onClick={props.off ? undefined : toggle}
            >
              {name}
            </div>
          );
        })}
      </div>
    );
  }

  /** Choices as pictures side by side, as Ardia's "Command bar style" has them. */
  function Pictures<T extends string>(props: {
    options: readonly (readonly [T, string, (ink: string) => object[]])[];
    value: T;
    onChange: (value: T) => void;
  }) {
    const ring = bind(false, (key) => {
      const index = props.options.findIndex(([value]) => value === props.value);
      const next = props.options[index + (key === "left" ? -1 : 1)];
      if (next && (key === "left" || key === "right")) props.onChange(next[0]);
    });
    const { accent, edge, off } = form();
    return (
      <div class={`flex flex-row gap-3 p-3 rounded-[12px] ${ring}`}>
        {props.options.map(([value, name, draw]) => {
          const on = value === props.value;
          return (
            <div class="flex flex-col flex-1 min-w-0 items-center gap-2" onClick={() => props.onChange(value)}>
              <div
                class={`flex w-full h-[64px] items-center justify-center overflow-hidden rounded-[10px] border-[2px] border-[${on ? accent : edge}] bg-[${off}]`}
              >
                <Canvas class={`w-[${PICTURE.width}px] h-[${PICTURE.height}px]`} commands={draw(isDark() ? "#ffffffb3" : "#000000a6")} />
              </div>
              <div class={`text-[12px] leading-[15px] ${on ? "text-foreground" : "text-muted"}`}>{name}</div>
            </div>
          );
        })}
      </div>
    );
  }

  function Button(props: { name: string; off?: boolean; onClick: () => void }) {
    const ring = bind(props.off, (key) => {
      if (key === "enter" || key === "space") props.onClick();
    });
    const { control } = form();
    const face = props.off ? "opacity-[0.45]" : "hover:bg-surface-hover";
    return (
      <div
        class={`flex items-center justify-center shrink-0 h-[28px] px-[10px] rounded-[8px] bg-[${control}] text-[13px] leading-[16px] text-foreground ${face} ${ring}`}
        onClick={props.off ? undefined : () => props.onClick()}
      >
        {props.name}
      </div>
    );
  }

  return { Switch, Slider, Choice, Several, Pictures, Button, clear, onKeyDown };
}
