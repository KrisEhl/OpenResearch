import { useContext, useId } from "react";
import { DirectionProvider } from "@base-ui/react/direction-provider";
import { Menu } from "@base-ui/react/menu";
import { Check, ChevronDown } from "lucide-react";
import { WorkspaceDomContext } from "@/components/ui/WorkspaceDom";
import { m } from "@/paraglide/messages.js";
import type { MainMetric } from "@/api/api.gen";
import { IconButton, MenuItem } from "@/components/ui";
import { MENU_LABEL, MENU_SEPARATOR } from "@/components/ui/MenuItem";

export function MainMetricMenu({ metric, options, onChange }: { metric: MainMetric | null; options: MainMetric[]; onChange: (metric: MainMetric | null) => void }) {
  const { portalContainer } = useContext(WorkspaceDomContext);
  const triggerId = useId();
  const listed = metric && !options.some((option) => option.name === metric.name) ? [metric, ...options] : options;
  const mark = (on: boolean) => <Check size={14} aria-hidden="true" className={on ? "shrink-0" : "invisible shrink-0"} />;
  return (
    <DirectionProvider direction={typeof document !== "undefined" && document.documentElement.dir === "rtl" ? "rtl" : "ltr"}>
      <Menu.Root triggerId={triggerId} modal={false}>
        <Menu.Trigger id={triggerId} render={<IconButton type="button" size="small" aria-label={m.experiments_climb_metric_menu()} />}>
          <ChevronDown size={16} aria-hidden="true" />
        </Menu.Trigger>
        <Menu.Portal container={portalContainer}>
          <Menu.Positioner className="z-70" positionMethod="fixed" align="start" sideOffset={4} collisionPadding={4}>
            <Menu.Popup className="outline-none max-h-(--available-height) w-72 max-w-[calc(100vw-1rem)] overflow-y-auto rounded-lg border border-border bg-background p-1.5 shadow-menu">
              <div className={MENU_LABEL}>{m.experiments_climb_metric_menu()}</div>
              <Menu.Item nativeButton render={<MenuItem className="justify-start data-highlighted:bg-surface" />} onClick={() => onChange(null)}>
                {mark(!metric)}
                {m.experiments_climb_metric_auto()}
              </Menu.Item>
              {listed.map((option) => (
                <Menu.Item key={option.name} nativeButton render={<MenuItem className="justify-start data-highlighted:bg-surface" />} onClick={() => onChange(option)}>
                  {mark(metric?.name === option.name)}
                  <span dir="auto" className="min-w-0 truncate">{option.label}</span>
                </Menu.Item>
              ))}
              <div className={MENU_SEPARATOR} />
              <p className="m-0 px-2 py-1.5 text-xs text-ink-subtext">{m.experiments_climb_metric_hint()}</p>
            </Menu.Popup>
          </Menu.Positioner>
        </Menu.Portal>
      </Menu.Root>
    </DirectionProvider>
  );
}
