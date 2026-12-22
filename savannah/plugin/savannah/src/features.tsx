/** The rows of a page of settings: a switch for each feature, and a slider for a number. */
import { Row, type useControls } from "./controls.tsx";
import { NUMBERS, type Adjustable, type Switchable } from "./schema.ts";
import type { useSettings } from "./use-settings.ts";

export type Feature = [name: Switchable, title: string, detail: string];

export function useFeatures({ Switch, Slider }: ReturnType<typeof useControls>, settings: ReturnType<typeof useSettings>) {
  const rows = (features: Feature[]) =>
    features.map(([name, title, detail]) => (
      <Row title={title} detail={detail}>
        <Switch on={settings.get()[name]} onChange={(on) => void settings.update((doc) => (doc[name] = on))} />
      </Row>
    ));
  const slider = (name: Adjustable, title: string, detail: string, unit = "") => {
    const { min, max, step } = NUMBERS[name];
    const value = settings.get()[name];
    return (
      <Row title={title} detail={detail}>
        <Slider
          value={(value - min) / (max - min)}
          label={`${value}${unit}`}
          onChange={(at) => {
            const next = Math.round((min + at * (max - min)) / step) * step;
            if (next !== settings.get()[name]) void settings.update((doc) => (doc[name] = next));
          }}
        />
      </Row>
    );
  };
  return { rows, slider };
}
