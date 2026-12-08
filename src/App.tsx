import { Match, Show, Switch, createSignal, onCleanup } from "solid-js";
import ApiView from "./ApiView";
import { css } from "styled-system/css";
import { api, type ApiBudget } from "./api";
import PortfolioView from "./PortfolioView";
import SettingsView from "./SettingsView";
import StrategiesView from "./StrategiesView";
import NotificationsView from "./NotificationsView";
import OpportunitiesView from "./OpportunitiesView";
import TrackersView from "./TrackersView";
import { Badge, Tabs } from "./ui";
import { spacer } from "./ui/styles";
import { store } from "./store";

const TABS = [["portfolio", "Portfolio"], ["strategies", "Strategies"], ["trackers", "Trackers"], ["opportunities", "Opportunities"], ["notifications", "Notifications"], ["api", "API"], ["settings", "Settings"]] as const;
type Tab = (typeof TABS)[number][0];

const ui = {
  app: css({ display: "flex", flexDirection: "column", h: "full" }),
  bar: css({ display: "flex", alignItems: "center", gap: "2", px: "3", py: "2", bg: "bg.surface", "& h1": { fontSize: "md", fontWeight: "bold", m: "0" } }),
  main: css({ flex: "1", minH: "0", overflow: "auto", "& > div": { maxW: "1500px", mx: "auto", p: "3" } }),
};

export default function App() {
  const saved = store.get<string>("tab", "portfolio");
  const [tab, setTab] = createSignal<Tab>(TABS.some((t) => t[0] === saved) ? (saved as Tab) : "portfolio");
  const open = (t: Tab) => {
    setTab(t);
    store.set("tab", t);
  };
  const [budget, setBudget] = createSignal<ApiBudget | null>(null);
  const refreshBudget = () => api.apiBudget().then(setBudget).catch(() => setBudget(null));
  refreshBudget();
  const timer = setInterval(refreshBudget, 60_000);
  // each call (or refusal) changes what's left: follow the API log
  let soon: ReturnType<typeof setTimeout> | undefined;
  const unlisten = api.onApiLog(() => { clearTimeout(soon); soon = setTimeout(refreshBudget, 200); }).catch(() => undefined);
  onCleanup(() => { clearInterval(timer); clearTimeout(soon); void unlisten.then((u) => u?.()); });

  return (
    <div class={ui.app}>
      <div class={ui.bar}>
        <h1>Investments</h1>
        <span class={spacer} />
        <Show when={budget()}>
          {(b) => (
            <button type="button" class={css({ all: "unset", cursor: "pointer", display: "inline-flex", gap: "1.5", alignItems: "center" })}
              onClick={() => open(b().provider === "none" ? "settings" : "api")}
              title={b().provider === "none" ? "No API key: add one in Settings" : "Market data providers: budget, queue and log (API tab)"}>
              <Show when={b().provider === "none"} fallback={
                <Badge plain tone={b().left_today === 0 ? "dangerOutline" : b().left_today <= b().reserved_for_prices ? "warnOutline" : "neutral"}
                  title={`API budget today, all providers with a key (${b().provider_name}; resets at midnight UTC): ${b().used_today} of ${b().calls_per_day} calls used.\n${b().reserved_for_prices} are kept for price refreshes.`}>
                  {b().left_today}/{b().calls_per_day} calls left
                </Badge>
              }>
                <Badge tone="warnOutline">no API key</Badge>
              </Show>
            </button>
          )}
        </Show>
      </div>
      <Tabs value={tab()} onChange={open} items={TABS} />
      <main class={ui.main}>
        <div>
          <Switch>
            <Match when={tab() === "portfolio"}><PortfolioView onBudget={refreshBudget} /></Match>
            <Match when={tab() === "strategies"}><StrategiesView /></Match>
            <Match when={tab() === "trackers"}><TrackersView /></Match>
            <Match when={tab() === "opportunities"}><OpportunitiesView /></Match>
            <Match when={tab() === "notifications"}><NotificationsView /></Match>
            <Match when={tab() === "api"}><ApiView /></Match>
            <Match when={tab() === "settings"}><SettingsView onSaved={() => refreshBudget()} /></Match>
          </Switch>
        </div>
      </main>
    </div>
  );
}
