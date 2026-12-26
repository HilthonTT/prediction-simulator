import { Pause, Play, RotateCcw, SlidersHorizontal, X } from "lucide-react";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  api,
  CLASSES,
  COLORS,
  DEFAULTS,
  likely,
  percent,
  POLICIES,
  whole,
  WORLDS,
  type EggView,
  type Shares,
  type Why,
  type Policy,
  type Settings,
  type SmallEgg,
  type Snapshot,
} from "../api";
import { CareBands } from "../parts/Care";
import { LineChart, useWidth } from "../parts/Chart";
import {
  BUTTON,
  CARD,
  Header,
  ICON,
  Loading,
  Meter,
  PRIMARY,
  Slider,
  SMALL,
  Tabs,
  TITLE,
} from "../parts/Controls";
import { Egg, Hatchling, Nest, shellColor } from "../parts/Egg";
import { Lines, Log } from "../parts/Log";
import { Dot, Legend, ShareBars } from "../parts/Shares";
import { Reasons, WhatIf } from "../parts/Why";

/** Milliseconds between two looks at the hatchery. */
const TICK = 100;
/** Pixels for an egg with its number, and around the eggs in their card. */
const CELL = { width: 72, height: 86 };
const PADDING = 14;
const TITLE_HEIGHT = 50;
const SPEEDS = [
  { value: 0.5, name: "Slow" },
  { value: 2, name: "Normal" },
  { value: 6, name: "Fast" },
];

const PANELS = [
  { value: "results", name: "Results", title: "Results (R)" },
  { value: "care", name: "Care", title: "What nests do (C)" },
  { value: "log", name: "Log", title: "What happened (L)" },
] as const;
type Panel = (typeof PANELS)[number]["value"];

type Props = {
  active: boolean;
  settings: Settings;
  onSettings: (settings: Settings) => void;
};

export function HatcheryView({ active, settings, onSettings }: Props) {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [playing, setPlaying] = useState(true);
  const [speed, setSpeed] = useState(2);
  const [selected, setSelected] = useState<number | null>(null);
  const [egg, setEgg] = useState<EggView | null>(null);
  const [open, setOpen] = useState(false);
  const [panel, setPanel] = useState<Panel>("results");
  const [slow, setSlow] = useState(false);
  const running = active && playing && snapshot !== null;

  // One question at a time, so the answers come back in order.
  const line = useRef<Promise<unknown>>(Promise.resolve());
  const day = useRef(0);
  const ask = (question: () => Promise<Snapshot> | null) => {
    const answer = line.current.then(async () => {
      const snapshot = await question();
      if (!snapshot) return;
      day.current = snapshot.day;
      setSnapshot(snapshot);
    });
    line.current = answer.catch(console.error);
    return line.current;
  };

  // Only the newest settings count, so skip the ones a slider passed on its way.
  const changes = useRef(0);
  const starts = useRef(0);
  const configure = (settings: Settings) => {
    const change = ++changes.current;
    return ask(() => (change === changes.current ? api.configure(settings) : null));
  };
  const start = async (settings: Settings, again: boolean) => {
    changes.current++;
    const start = ++starts.current;
    const timer = setTimeout(() => setSlow(true), 400);
    await ask(() =>
      start === starts.current ? api.start(settings, again ? day.current : 0) : null,
    );
    clearTimeout(timer);
    if (start === starts.current) setSlow(false);
  };

  useEffect(() => {
    start(settings, false);
  }, []);

  // Asks for the next moment, and waits for the answer before asking again.
  useEffect(() => {
    if (!running) return;
    let stopped = false;
    let timer = 0;
    const next = async () => {
      const started = performance.now();
      await ask(() => (stopped ? null : api.tick((speed * TICK) / 1000)));
      if (stopped) return;
      timer = window.setTimeout(next, Math.max(0, TICK - (performance.now() - started)));
    };
    timer = window.setTimeout(next, TICK);
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [running, speed]);

  useEffect(() => {
    if (selected === null) return setEgg(null);
    let old = false;
    api.egg(selected).then((view) => !old && setEgg(view));
    return () => {
      old = true;
    };
  }, [selected, snapshot]);

  useEffect(() => {
    if (!active) return;
    const press = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setSelected(null);
        setOpen(false);
      }
      // On a button, space already presses that button.
      if (event.key === " " && !(event.target as Element).closest("button, input, summary")) {
        event.preventDefault();
        setPlaying((playing) => !playing);
      }
      const next = { r: "results", c: "care", l: "log" }[event.key];
      if (next && !event.ctrlKey && !event.metaKey && !event.altKey) {
        setPanel(next as Panel);
        setSelected(null);
        setOpen(false);
      }
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, [active]);

  const change = (settings: Settings) => {
    onSettings(settings);
    configure(settings);
  };
  // Replays the same eggs in the other world or with the other rule, or the results would mix.
  const replay = (next: Settings) => {
    onSettings(next);
    setSelected(null);
    start(next, true);
  };
  const choose = (policy: Policy) => replay({ ...settings, policy });
  const restart = () => {
    setSelected(null);
    start(settings, false);
    setPlaying(true);
  };

  const select = (id: number) => {
    setSelected(id);
    setOpen(false); // the settings would hide the egg
  };

  if (!snapshot) return <Loading text="Training the models on 1,600 eggs…" />;
  const Icon = playing ? Pause : Play;
  return (
    <>
      <Header title="Hatchery" about={slow ? "Catching up…" : `Day ${Math.floor(snapshot.day)}`}>
        <button className={BUTTON} aria-expanded={open} onClick={() => setOpen(!open)}>
          <SlidersHorizontal size={15} />
          Settings
        </button>
        <Tabs label="Speed" value={speed} options={SPEEDS} onChange={setSpeed} />
        <button
          className={ICON}
          onClick={restart}
          title="Start again from day 0"
          aria-label="Start again"
        >
          <RotateCcw size={16} />
        </button>
        <button className={`${PRIMARY} w-28`} onClick={() => setPlaying(!playing)}>
          <Icon size={15} fill="currentColor" />
          {playing ? "Pause" : "Play"}
        </button>
      </Header>
      <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_300px] gap-4 pr-5 pl-8">
        <div className="flex min-h-0 flex-col gap-4">
          <div>
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
              <h2 className={TITLE}>Warm nests go to</h2>
              <Tabs
                label="Who gets the warm nests"
                value={settings.policy}
                // "Train again every" already does this here, for any rule.
                options={Object.entries(POLICIES)
                  .filter(([value]) => value !== "retrained")
                  .map(([value, { name }]) => ({ value: value as Policy, name }))}
                onChange={choose}
                wrap
              />
            </div>
            <p className={`mt-2 ${SMALL}`}>
              {POLICIES[settings.policy].about} Every rule gets the same eggs.
            </p>
          </div>
          <Stats snapshot={snapshot} />
          <Scene snapshot={snapshot} selected={selected} still={!running} onSelect={select} />
        </div>
        <aside className="flex min-h-0 flex-col gap-4 overflow-y-auto pr-1 pb-8 [scrollbar-gutter:stable]">
          {open ? (
            <SettingsPanel
              settings={settings}
              onChange={change}
              onReplay={replay}
              onClose={() => setOpen(false)}
            />
          ) : egg ? (
            <EggPanel
              key={egg.id}
              egg={egg}
              day={Math.floor(snapshot.day)}
              who={settings.policy === "learner" ? "the learner" : "the model"}
              onClose={() => setSelected(null)}
            />
          ) : (
            <>
              <Tabs
                label="What to see"
                value={panel}
                options={[...PANELS]}
                onChange={setPanel}
                wide
              />
              {panel === "results" && <Results snapshot={snapshot} onSelect={select} />}
              {panel === "care" && (
                <section className={`${CARD} grid gap-3`}>
                  <h3 className={TITLE}>Frail eggs a warm nest saves</h3>
                  <CareBands care={snapshot.care} used={settings.policy === "explorer"} />
                </section>
              )}
              {panel === "log" && (
                <section className={`${CARD} grid grid-cols-[minmax(0,1fr)] gap-4`}>
                  <Log snapshot={snapshot} onSelect={select} />
                </section>
              )}
            </>
          )}
        </aside>
      </div>
    </>
  );
}

/** The numbers to keep an eye on, whatever the panel on the right shows. */
function Stats({ snapshot }: { snapshot: Snapshot }) {
  const used = snapshot.eggs.filter((egg) => egg.nest !== null).length;
  const frail = snapshot.saved + snapshot.hatched[1];
  const stats = [
    ["Frail eggs saved", snapshot.saved, `of ${frail}`],
    ["Coins", whole(snapshot.money), ""],
    [
      "Emberwood",
      whole(snapshot.wood),
      used ? `${Math.round(snapshot.wood / (3 * used))} days` : "",
    ],
    ["Eggs hatched", snapshot.hatched.reduce((a, b) => a + b), ""],
  ];
  return (
    <dl className="grid grid-cols-4 rounded-card border border-border bg-surface">
      {stats.map(([name, value, note]) => (
        <div
          key={name}
          className="border-border px-5 py-3 whitespace-nowrap not-first:border-l max-[1100px]:px-4"
        >
          <dt className="text-[13px] text-faint">{name}</dt>
          <dd className="text-xl font-semibold tracking-tight">
            {value}
            <span className="ml-1.5 text-[13px] font-normal tracking-normal text-faint">
              {note}
            </span>
          </dd>
        </div>
      ))}
    </dl>
  );
}

/** Keeps every egg in its own place on the floor, so only eggs that really move do. */
function useFloor(eggs: SmallEgg[]) {
  const places = useRef(new Map<number, number>());
  return useMemo(() => {
    const floor = eggs.filter((egg) => egg.nest === null);
    const here = new Set(floor.map((egg) => egg.id));
    for (const id of places.current.keys()) {
      if (!here.has(id)) places.current.delete(id);
    }
    const taken = new Set(places.current.values());
    let free = 0;
    for (const { id } of floor) {
      if (places.current.has(id)) continue;
      while (taken.has(free)) free++;
      places.current.set(id, free);
      taken.add(free);
    }
    return new Map(places.current);
  }, [eggs]);
}

function Scene(props: {
  snapshot: Snapshot;
  selected: number | null;
  /** Nothing moves while the time stands still. */
  still: boolean;
  onSelect: (id: number) => void;
}) {
  const { snapshot } = props;
  const [ref, width] = useWidth();
  const floor = useFloor(snapshot.eggs);
  const inside = width - 2 * PADDING;
  const columns = Math.max(1, Math.floor(inside / CELL.width));
  const cell = inside / columns;
  const place = (index: number, top: number) => {
    const x = PADDING + (index % columns) * cell + (cell - CELL.width) / 2;
    const y = top + Math.floor(index / columns) * CELL.height;
    return { transform: `translate(${x}px, ${y}px)`, width: CELL.width, height: CELL.height };
  };
  const tall = (count: number) => TITLE_HEIGHT + Math.ceil(count / columns) * CELL.height + 12;

  const nestsHeight = tall(snapshot.nests);
  const floorTop = nestsHeight + 16;
  const floorHeight = tall(Math.max(-1, ...floor.values()) + 1);
  const used = snapshot.eggs.length - floor.size;

  return (
    <div
      className={`-mr-3 min-h-0 flex-1 overflow-x-hidden overflow-y-auto pr-1 pb-8 [scrollbar-gutter:stable] ${props.still ? "[&_.animate-wobble]:[animation-play-state:paused]" : ""}`}
      ref={ref}
    >
      <div className="relative min-h-full" style={{ height: floorTop + floorHeight }}>
        <Area
          title="Warm nests"
          note={`${used} of ${snapshot.nests} in use`}
          top={0}
          height={nestsHeight}
        />
        <Area title="Waiting eggs" note={String(floor.size)} top={floorTop} height={floorHeight}>
          <Legend />
        </Area>
        {width > 0 &&
          Array.from({ length: snapshot.nests }, (_, i) => (
            <div key={i} className="absolute top-0 left-0" style={place(i, TITLE_HEIGHT)}>
              <Nest className="absolute top-[35px] left-1.5 w-[60px]" />
            </div>
          ))}
        {width > 0 &&
          snapshot.eggs.map((egg) => {
            const nested = egg.nest !== null;
            const guess = likely(egg.shares);
            const text = `${CLASSES[guess]} ${percent(egg.shares[guess])}`;
            return (
              <button
                key={egg.id}
                className="absolute top-0 left-0 rounded-xl pt-1.5 transition-transform duration-500 ease-out hover:bg-hover/60 aria-pressed:bg-accent-bg"
                aria-pressed={props.selected === egg.id}
                aria-label={`Egg ${egg.id}, likely ${text}`}
                title={`Egg ${egg.id}: ${text}`}
                style={
                  nested
                    ? place(egg.nest!, TITLE_HEIGHT)
                    : place(floor.get(egg.id)!, floorTop + TITLE_HEIGHT)
                }
                onClick={() => props.onSelect(egg.id)}
              >
                {/* An egg in a nest sinks into it. */}
                <span className={nested ? "block h-[39px] overflow-hidden" : "block h-[52px]"}>
                  <Egg
                    color={shellColor(egg.shares)}
                    shell={egg.shell}
                    progress={egg.progress}
                    className="mx-auto h-[52px]"
                  />
                </span>
                <span className={`block text-xs text-muted ${nested ? "mt-[27px]" : "mt-1.5"}`}>
                  {percent(egg.shares[guess])}
                </span>
              </button>
            );
          })}
      </div>
    </div>
  );
}

function Area(props: {
  title: string;
  note: string;
  top: number;
  height: number;
  children?: ReactNode;
}) {
  return (
    <section
      className="absolute inset-x-0 flex items-start gap-2 rounded-card border border-border bg-surface px-5 pt-4"
      style={{ top: props.top, height: props.height }}
    >
      <h3 className={TITLE}>{props.title}</h3>
      <span className="mr-auto text-[15px] text-faint">{props.note}</span>
      {props.children}
    </section>
  );
}

function Results({ snapshot, onSelect }: { snapshot: Snapshot; onSelect: (id: number) => void }) {
  const total = snapshot.hatched.reduce((a, b) => a + b);
  const frail = snapshot.saved + snapshot.hatched[1];
  const [judged, right] = snapshot.judged[snapshot.judged.length - 1];
  return (
    <>
      <section className={`${CARD} grid gap-3`}>
        <h3 className="flex justify-between text-muted">
          Frail eggs saved
          <span className="font-medium text-text">
            {percent(snapshot.saved / Math.max(1, frail))}
          </span>
        </h3>
        <Meter part={snapshot.saved / Math.max(1, frail)} color="var(--accent-line)" />
        {total === 0 && <p className={SMALL}>The first eggs hatch on day 14.</p>}
      </section>
      <section className={`${CARD} grid gap-3`}>
        <h3 className={TITLE}>
          Hatched <span className="font-normal text-faint">{total}</span>
        </h3>
        <div className="flex h-1.5 gap-0.5 overflow-hidden rounded-pill bg-raised">
          {snapshot.hatched.map((count, i) => (
            <div key={i} style={{ flexGrow: count, background: COLORS[i] }} />
          ))}
        </div>
        <dl className="grid gap-1.5">
          {CLASSES.map((name, i) => (
            <div key={name} className="flex items-center gap-2">
              <Dot color={COLORS[i]} />
              <dt className="text-muted">{name}</dt>
              <dd className="ml-auto font-medium">{snapshot.hatched[i]}</dd>
            </div>
          ))}
        </dl>
        {snapshot.newest.length > 0 && (
          <div className="-mx-1.5 mt-1 grid grid-cols-4 gap-1 border-t border-border pt-3">
            {snapshot.newest.map(({ id, outcome, saved }) => {
              const text = `Egg ${id}: ${CLASSES[outcome]}${saved ? ", saved by its nest" : ""}`;
              return (
                <button
                  key={id}
                  className="h-[62px] rounded-lg pt-1 hover:bg-hover"
                  title={text}
                  aria-label={text}
                  onClick={() => onSelect(id)}
                >
                  <Hatchling outcome={outcome} className="mx-auto size-10" />
                  <span className="block h-4 text-[11px] text-accent-fg">{saved && "saved"}</span>
                </button>
              );
            })}
          </div>
        )}
      </section>
      {snapshot.learning.length > 1 && (
        <section className={CARD}>
          <h3 className={`mb-3 ${TITLE}`}>How the learner gets better</h3>
          <LineChart
            label="How often the learner and the model are right"
            height={150}
            x={[0, snapshot.learning.at(-1)![0]]}
            y={[0.3, 1]}
            floor
            xName="Eggs hatched"
            format={percent}
            series={[
              {
                name: "Learner",
                color: "var(--accent-line)",
                points: snapshot.learning.map(([eggs, learner]) => [eggs, learner]),
              },
              {
                name: "Model",
                color: "var(--faint)",
                dash: "5 5",
                points: snapshot.learning.map(([eggs, , model]) => [eggs, model]),
              },
            ]}
          />
        </section>
      )}
      <section className={CARD}>
        <h3 className={`mb-3 ${TITLE}`}>Coins</h3>
        <LineChart
          label="Coins over time"
          height={130}
          x={[0, Math.max(20, Math.ceil(snapshot.day))]}
          y={[0, 1000]}
          xName="Day"
          format={(value) => whole(value)}
          series={[{ name: "Coins", color: "var(--accent-line)", points: snapshot.coins }]}
        />
      </section>
      <p className={`px-1 ${SMALL}`}>
        {judged > 0 &&
          `With all checks done, ${percent(right / judged)} of the guesses were right. `}
        Click an egg to follow it.
      </p>
    </>
  );
}

function EggPanel(props: {
  egg: EggView;
  /** The learner changes its mind over time, so ask again every day. */
  day: number;
  who: string;
  onClose: () => void;
}) {
  const { egg, day, who } = props;
  const [why, setWhy] = useState<Why | null>(null);
  const [scores, setScores] = useState<(number | null)[] | null>(null);
  const [other, setOther] = useState<Shares | null>(null);
  useEffect(() => {
    let old = false;
    api.why(egg.id).then((why) => !old && setWhy(why));
    return () => {
      old = true;
    };
  }, [egg.id, egg.known, day, who]);
  useEffect(() => {
    if (!scores) return setOther(null);
    let old = false;
    api.whatIf(egg.id, scores).then((shares) => !old && setOther(shares));
    return () => {
      old = true;
    };
  }, [egg.id, egg.known, day, who, scores]);

  const shares = other ?? egg.shares;
  const guess = likely(shares);
  const learned = why && Math.abs(why.shares[guess] - shares[guess]) > 0.05;
  const hatched = egg.outcome !== null;
  const daysLeft = Math.max(1, Math.round(egg.daysLeft));
  const facts = [
    ["Checks known", `${egg.known} of ${egg.checks}`],
    ["Warm days", `${egg.warm}${egg.nested ? ", in a nest now" : ""}`],
    ["Shell", egg.shell],
    ["Nest bond", egg.bond],
  ];
  if (egg.worth !== null) {
    const coins = Math.round(egg.worth);
    facts.unshift(["A nest should earn", `${coins < 0 ? "−" : ""}${Math.abs(coins)} coins`]);
  }
  return (
    <section className={`${CARD} grid grid-cols-[minmax(0,1fr)] gap-5`}>
      <PanelTitle title={`Egg ${egg.id}`} onClose={props.onClose} />
      <div className="flex items-center gap-4">
        {hatched && !scores ? (
          <Hatchling outcome={egg.outcome!} className="w-16 shrink-0" />
        ) : (
          <Egg
            color={shellColor(shares)}
            shell={egg.shellIndex}
            progress={1 - egg.daysLeft / 14}
            className="w-14 shrink-0"
          />
        )}
        <div>
          <p className="font-medium">
            {hatched && !scores
              ? CLASSES[egg.outcome!]
              : `${CLASSES[guess]}, ${percent(shares[guess])} sure`}
          </p>
          <p className={SMALL}>
            {egg.saved
              ? "It was frail, but its warm nest saved it."
              : hatched
                ? `The last guess was ${CLASSES[guess]}.`
                : `Hatches in ${daysLeft} ${daysLeft === 1 ? "day" : "days"}`}
          </p>
        </div>
      </div>
      <ShareBars shares={shares} />
      {why && scores && (
        <WhatIf
          egg={egg}
          why={why}
          scores={scores}
          onChange={setScores}
          onDone={() => setScores(null)}
        />
      )}
      {why && !scores && (
        <>
          <Reasons why={why} guess={guess} who={who} />
          {learned && (
            <p className={SMALL}>
              It has learned more since the last check, so it would now say{" "}
              {percent(why.shares[guess])}.
            </p>
          )}
          {egg.known > 0 && (
            <button className={BUTTON} onClick={() => setScores(egg.scores.map(() => null))}>
              Try other scores
            </button>
          )}
        </>
      )}
      <div>
        <h3 className={`mb-3 ${TITLE}`}>How the guess changed</h3>
        <LineChart
          label="The model's guess after each check"
          height={170}
          x={[0, 14]}
          y={[0, 1]}
          xName="Days after arrival"
          format={percent}
          series={CLASSES.map((name, i) => ({
            name,
            color: COLORS[i],
            dots: true,
            points: egg.opinions.map(([day, shares]) => [day, shares[i]] as [number, number]),
          }))}
        />
      </div>
      <dl className="grid gap-1.5">
        {facts.map(([name, value]) => (
          <div key={name} className="flex justify-between">
            <dt className="text-muted">{name}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <div>
        <h3 className={`mb-2 ${TITLE}`}>Its story</h3>
        <Lines lines={egg.story} sameEgg />
      </div>
    </section>
  );
}

function PanelTitle({ title, onClose }: { title: string; onClose: () => void }) {
  return (
    <div className="-my-1 flex items-center justify-between">
      <h2 className={TITLE}>{title}</h2>
      <button
        className="-mr-2 grid size-8 place-items-center rounded-full text-muted hover:bg-hover hover:text-text"
        onClick={onClose}
        aria-label="Close"
      >
        <X size={17} />
      </button>
    </div>
  );
}

const LESSONS: Record<Settings["warmLessons"], { name: string; about: string }> = {
  skip: { name: "No", about: "A nest may have changed how they hatched, so leave them out." },
  naive: {
    name: "As is",
    about: "A trap: saved eggs teach that frail scores mean Thriving.",
  },
  correct: {
    name: "Corrected",
    about: "Guess what they would have been without a nest, and learn from that.",
  },
};

/** The world that these settings are, if they are one. */
function world(settings: Settings) {
  return WORLDS.find((world) => {
    const same = { ...DEFAULTS, ...world.settings };
    return Object.entries(same).every(
      ([key, value]) =>
        key === "policy" || key === "seed" || settings[key as keyof Settings] === value,
    );
  });
}

function SettingsPanel(props: {
  settings: Settings;
  onChange: (settings: Settings) => void;
  /** For changes that only make sense from the first day on. */
  onReplay: (settings: Settings) => void;
  onClose: () => void;
}) {
  const { settings } = props;
  const set = (part: Partial<Settings>) => props.onChange({ ...settings, ...part });
  const now = world(settings);
  return (
    <section className={`${CARD} grid grid-cols-[minmax(0,1fr)] gap-5`}>
      <PanelTitle title="Settings" onClose={props.onClose} />
      <div className="grid gap-2">
        <h3>World</h3>
        <div className="grid grid-cols-2 gap-1.5" role="radiogroup" aria-label="World">
          {WORLDS.map(({ name, settings: world }) => (
            <button
              key={name}
              role="radio"
              aria-checked={name === now?.name}
              className="h-8 rounded-pill bg-raised text-[13px] text-muted transition-colors duration-150 hover:bg-hover hover:text-text aria-checked:bg-accent-bg aria-checked:text-accent-fg"
              onClick={() =>
                props.onReplay({
                  ...DEFAULTS,
                  policy: settings.policy,
                  seed: settings.seed,
                  ...world,
                })
              }
            >
              {name}
            </button>
          ))}
        </div>
        <p className={SMALL}>{now?.about ?? "Your own mix of the settings below."}</p>
      </div>
      <Slider
        label="Warm nests"
        value={settings.nests}
        min={0}
        max={30}
        onChange={(nests) => set({ nests })}
      />
      <Slider
        label="New eggs a day"
        value={settings.eggsADay}
        min={1}
        max={15}
        onChange={(eggsADay) => set({ eggsADay })}
      />
      <Slider
        label="Keepers"
        hint="With too few keepers, eggs miss some of their checks."
        value={settings.keepers}
        min={0}
        max={6}
        onChange={(keepers) => set({ keepers })}
      />
      <details className="[&[open]>summary]:mb-5 [&>label+label]:mt-5">
        <summary className="text-muted hover:text-text">More settings</summary>
        <Slider
          label="Frail eggs a nest can save"
          hint="An assumption: the data says nothing about care."
          value={settings.careEffect}
          min={0}
          max={1}
          step={0.05}
          format={percent}
          onChange={(careEffect) => set({ careEffect })}
        />
        <Slider
          label="Depends on the nest bond"
          hint="How much more care does for an imprinted egg than for one without a bond."
          value={settings.careSpread}
          min={0}
          max={1}
          step={0.05}
          format={(spread) => (spread ? `${Math.round(100 * spread)} points` : "no")}
          onChange={(careSpread) => set({ careSpread })}
        />
        <Slider
          label="Warm days an egg needs"
          value={settings.warmDays}
          min={1}
          max={12}
          onChange={(warmDays) => set({ warmDays })}
        />
        <Slider
          label="Least chance of Frail"
          hint="The model skips eggs below this."
          value={settings.minFrail}
          min={0}
          max={0.9}
          step={0.05}
          format={percent}
          onChange={(minFrail) => set({ minFrail })}
        />
        <Slider
          label="Checks that get skipped"
          value={settings.skipChance}
          min={0}
          max={0.5}
          step={0.01}
          format={percent}
          onChange={(skipChance) => set({ skipChance })}
        />
        <Slider
          label="Scores change over time"
          hint="How much every score moves in 100 days."
          value={settings.drift}
          min={-3}
          max={3}
          step={0.5}
          onChange={(drift) => set({ drift })}
        />
        <Slider
          label="Train again every"
          hint="Learns from the newest eggs. Takes a moment each time."
          value={settings.retrainEvery}
          min={0}
          max={60}
          step={5}
          format={(days) => (days ? `${days} days` : "never")}
          onChange={(retrainEvery) => set({ retrainEvery })}
        />
        <Slider
          label="Eggs to learn from"
          hint="The newest ones. Fewer follow changing scores faster, more are steadier."
          value={settings.window}
          min={100}
          max={1600}
          step={100}
          onChange={(window) => set({ window })}
        />
        <div className="my-5 grid gap-2">
          <h3>Learn from eggs that had a nest</h3>
          <Tabs
            label="Learn from eggs that had a nest"
            value={settings.warmLessons}
            options={Object.entries(LESSONS).map(([value, { name }]) => ({
              value: value as Settings["warmLessons"],
              name,
            }))}
            onChange={(warmLessons) => set({ warmLessons })}
            wide
          />
          <p className={SMALL}>{LESSONS[settings.warmLessons].about}</p>
        </div>
        <label className="flex gap-3">
          <input
            type="checkbox"
            className="mt-0.5 size-4 shrink-0 accent-accent"
            checked={settings.fastWood}
            onChange={(event) => set({ fastWood: event.target.checked })}
          />
          <span>
            Buy firewood nearby
            <span className={`block ${SMALL}`}>
              Arrives fast, but costs 2 coins instead of 1.2.
            </span>
          </span>
        </label>
      </details>
      <button
        className={BUTTON}
        onClick={() =>
          props.onChange({ ...DEFAULTS, policy: settings.policy, seed: settings.seed })
        }
      >
        Back to the defaults
      </button>
    </section>
  );
}
