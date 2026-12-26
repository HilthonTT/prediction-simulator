import { Trophy } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import {
  api,
  percent,
  POLICIES,
  type Estimate,
  type Policy,
  type Rule,
  type Settings,
} from "../api";
import { LineChart } from "../parts/Chart";
import { BUTTON, CARD, Header, Meter, Page, PRIMARY, SMALL, Tabs, TITLE } from "../parts/Controls";

const LENGTHS = [
  { value: 10, name: "Quick" },
  { value: 20, name: "Normal" },
  { value: 80, name: "Precise" },
];
const DAYS = 120;
const RULES: Policy[] = [
  "perfect",
  "model",
  "worth",
  "explorer",
  "retrained",
  "learner",
  "random",
  "oldest",
];

const MEASURES = {
  saved: { name: "Eggs saved", title: "Frail eggs saved, out of every 100 hatched" },
  gain: { name: "Coins gained", title: "Coins gained a day, compared with no nests" },
} as const;
type Measure = keyof typeof MEASURES;

/** The model stands out, the others stay grey. Outcome colors would mean something else. */
const STYLES: Record<Policy, { color: string; dash?: string; width: number }> = {
  model: { color: "var(--accent-line)", width: 3.5 },
  retrained: { color: "var(--accent-line)", width: 1.5 },
  learner: { color: "var(--accent-line)", dash: "6 5", width: 2.5 },
  worth: { color: "var(--muted)", width: 1.5 },
  explorer: { color: "var(--muted)", dash: "6 5", width: 2 },
  perfect: { color: "var(--text)", dash: "6 5", width: 2 },
  random: { color: "var(--faint)", width: 2 },
  oldest: { color: "var(--faint)", dash: "1.5 5", width: 2.5 },
  nobody: { color: "var(--faint)", width: 2 },
};

/** One decimal. Adding 0 turns -0 into 0. */
const short = (value: number) => (Math.round(10 * value) / 10 + 0).toFixed(1);
const range = ([average, margin]: Estimate) => `${short(average)} ± ${short(margin)}`;

export function CompareView({ active, settings }: { active: boolean; settings: Settings }) {
  const [repeats, setRepeats] = useState(20);
  const [rules, setRules] = useState<Rule[] | null>(null);
  const [tested, setTested] = useState<Settings | null>(null);
  const [progress, setProgress] = useState<number | null>(null);
  const [nests, setNests] = useState(10);
  const [measure, setMeasure] = useState<Measure>("saved");
  const [runs, setRuns] = useState(0);
  const [stopped, setStopped] = useState(false);
  const started = useRef(false);
  const running = progress !== null;

  const run = async () => {
    setProgress(0);
    setRuns(repeats * 54);
    const answer = await api.compare(settings, repeats, DAYS);
    if (answer) {
      setRules(answer);
      setTested(settings);
    }
    setStopped(!answer);
    setProgress(null);
  };

  // The first visit should show an answer, not an empty page.
  useEffect(() => {
    if (!active || started.current) return;
    started.current = true;
    run();
  }, [active]);

  useEffect(() => {
    if (!running) return;
    const timer = setInterval(async () => {
      const { done, total } = await api.compareProgress();
      setProgress((now) => (now === null || !total ? now : done / total));
    }, 150);
    return () => clearInterval(timer);
  }, [running]);

  const { policy: _, nests: __, seed: ___, ...now } = settings;
  const changed =
    tested !== null &&
    Object.entries(now).some(([key, value]) => tested[key as keyof Settings] !== value);

  return (
    <>
      <Header
        title="Compare"
        about="Is the model better than a simple rule? Every rule gets the same eggs."
      >
        <Tabs label="Length of the test" value={repeats} options={LENGTHS} onChange={setRepeats} />
        {running ? (
          <button className={`${BUTTON} w-28`} onClick={() => api.compareStop()}>
            Stop
          </button>
        ) : (
          <button className={`${PRIMARY} w-28`} onClick={run}>
            Run again
          </button>
        )}
      </Header>
      <Page>
        {running && (
          <div
            className={`${CARD} grid gap-3`}
            role="progressbar"
            aria-valuenow={Math.round(100 * progress)}
          >
            <p className="text-muted">
              Running {runs} hatcheries of {DAYS} days…
            </p>
            <Meter part={progress} color="var(--accent-line)" />
          </div>
        )}
        {changed && !running && (
          <p className="rounded-card bg-accent-bg px-5 py-3 text-accent-fg">
            You changed the settings. Run again to see what that does.
          </p>
        )}
        {!rules && stopped && !running && (
          <p className="text-muted">Stopped. Run again to see the answer.</p>
        )}
        {rules && (
          <Answer
            rules={rules}
            nests={nests}
            onNests={setNests}
            measure={measure}
            onMeasure={setMeasure}
            careEffect={tested!.careEffect}
            careSpread={tested!.careSpread}
          />
        )}
      </Page>
    </>
  );
}

function Answer(props: {
  rules: Rule[];
  nests: number;
  onNests: (nests: number) => void;
  measure: Measure;
  onMeasure: (measure: Measure) => void;
  careEffect: number;
  careSpread: number;
}) {
  const { rules, nests, measure } = props;
  const counts = [...new Set(rules.map((rule) => rule.nests))];
  const find = (policy: Policy, count = nests) =>
    rules.find((rule) => rule.policy === policy && rule.nests === count)!;
  const model = find("model").saved;
  const random = find("random").saved;
  const clear = Math.abs(model[0] - random[0]) > model[1] + random[1];
  const verdict = !clear
    ? "The model is about as good as picking at random."
    : model[0] > random[0]
      ? `The model saves ${(model[0] / Math.max(random[0], 0.1)).toFixed(1)} times as many eggs as picking at random.`
      : "Picking at random saves more eggs than the model.";
  const real = RULES.filter((policy) => policy !== "perfect");
  const best = real.reduce((a, b) => (find(b).gain[0] > find(a).gain[0] ? b : a));
  const coins = find(best).gain;
  const close = real.filter(
    (policy) => policy !== best && coins[0] - find(policy).gain[0] < coins[1],
  );
  const shown = RULES.map((policy) => ({ policy, value: find(policy)[measure] }));
  const top = Math.max(...real.map((policy) => find(policy)[measure][0]));
  const most = Math.max(...shown.map(({ value }) => Math.abs(value[0])), 0.1);
  const negative = shown.some(({ value }) => value[0] < 0);

  return (
    <>
      <section className={`${CARD} grid gap-5`}>
        <div>
          <h2 className="text-xl font-semibold tracking-tight">{verdict}</h2>
          <p className="mt-1 text-muted">
            {coins[0] <= coins[1]
              ? "No rule clearly earns back its firewood here."
              : `${POLICIES[best].name} earns the most: ${short(coins[0])} coins a day more than without nests.`}
            {coins[0] > coins[1] && close.length > 0 && (
              <> Too close to call: {close.map((policy) => POLICIES[policy].name).join(", ")}.</>
            )}
          </p>
        </div>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3 text-muted">
            With
            <Tabs
              label="Warm nests"
              value={nests}
              options={counts.map((value) => ({ value, name: String(value) }))}
              onChange={props.onNests}
            />
            warm nests
          </div>
          <Tabs
            label="What to compare"
            value={measure}
            options={Object.entries(MEASURES).map(([value, { name }]) => ({
              value: value as Measure,
              name,
            }))}
            onChange={props.onMeasure}
          />
        </div>
        <div className="grid gap-2.5">
          {shown.map(({ policy, value }) => {
            const width = `${(Math.abs(value[0]) / most) * (negative ? 50 : 100)}%`;
            const side = value[0] < 0 ? { right: "50%" } : { left: negative ? "50%" : 0 };
            const model = policy === "model";
            const among = policy !== "perfect" && top - value[0] < value[1];
            return (
              <div
                key={policy}
                title={POLICIES[policy].about}
                className="grid grid-cols-[110px_1fr_90px] items-center gap-4"
              >
                <span className={`flex items-center gap-2 ${model ? "font-medium" : "text-muted"}`}>
                  {POLICIES[policy].name}
                  {among && (
                    <Trophy size={14} className="text-accent-fg" aria-label="Among the best" />
                  )}
                </span>
                <div className="relative h-5">
                  <div
                    className={`absolute h-full rounded-md transition-[width] duration-300 ${model ? "bg-accent" : "bg-line"}`}
                    style={{ width, ...side }}
                  />
                </div>
                <span className={`text-right ${model ? "font-medium" : "text-muted"}`}>
                  {range(value)}
                </span>
              </div>
            );
          })}
        </div>
        <p className={SMALL}>{MEASURES[measure].title}</p>
      </section>
      <section className={CARD}>
        <h3 className={`mb-4 ${TITLE}`}>With more or fewer nests</h3>
        <LineChart
          label={MEASURES[measure].title}
          height={250}
          names
          x={[0, Math.max(...counts)]}
          xName="Warm nests"
          format={(value) => String(Number(value.toFixed(1)))}
          series={RULES.map((policy) => ({
            name: POLICIES[policy].name,
            ...STYLES[policy],
            points: counts.map((count) => [count, find(policy, count)[measure][0]]),
            margins: counts.map((count) => find(policy, count)[measure][1]),
          }))}
        />
        <p className={`mt-4 ${SMALL}`}>
          This assumes a warm nest saves {percent(props.careEffect)} of the frail eggs
          {props.careSpread > 0 && ", more if they have a strong nest bond"}. The data cannot
          confirm that number. Change it under Settings in the hatchery.
        </p>
      </section>
      <details className={CARD}>
        <summary className="text-muted hover:text-text">All numbers</summary>
        <table className="mt-3 w-full text-left">
          <thead className="text-[13px] text-faint">
            <tr>
              {[
                "Nests",
                "Go to",
                "Saved per 100",
                "Coins gained",
                "Coins a day",
                "On frail eggs",
              ].map((name) => (
                <th key={name} className="py-2 font-normal">
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rules
              .filter((rule) => rule.policy !== "nobody")
              .map((rule) => (
                <tr
                  key={rule.policy + rule.nests}
                  className={`border-t border-border [&>td]:py-2 ${rule.policy === "model" ? "font-medium" : "text-muted"}`}
                >
                  <td>{rule.nests}</td>
                  <td>{POLICIES[rule.policy].name}</td>
                  <td>{range(rule.saved)}</td>
                  <td>{range(rule.gain)}</td>
                  <td>{range(rule.profit)}</td>
                  <td>{percent(rule.wellUsed[0])}</td>
                </tr>
              ))}
          </tbody>
        </table>
      </details>
    </>
  );
}
