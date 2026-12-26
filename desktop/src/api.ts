// Everything the window asks the Rust side. The types match the structs in src-tauri/src.
import { invoke } from "@tauri-apps/api/core";

export type Shares = [number, number, number];
export type Policy =
  | "model"
  | "retrained"
  | "learner"
  | "worth"
  | "explorer"
  | "random"
  | "oldest"
  | "nobody"
  | "perfect";

export const CLASSES = ["Thriving", "Frail", "Dormant"] as const;
export const COLORS = ["var(--thriving)", "var(--frail)", "var(--dormant)"] as const;

export const POLICIES: Record<Policy, { name: string; about: string }> = {
  model: { name: "The model", about: "The model picks the eggs that most likely turn out frail." },
  retrained: {
    name: "Retrained",
    about: "The model, but trained again and again on the newest eggs.",
  },
  learner: {
    name: "The learner",
    about: "A neural network that starts knowing nothing, and learns from every egg that hatches.",
  },
  worth: {
    name: "By coins",
    about: "The model, but only if saving the egg should earn more than its firewood costs.",
  },
  explorer: {
    name: "Explorer",
    about: "Weighs the coins too, but has to find out by trying which eggs a warm nest helps.",
  },
  random: { name: "Random", about: "Any egg can get a free nest." },
  oldest: { name: "Oldest first", about: "The egg closest to hatching goes first." },
  nobody: { name: "No nests", about: "No egg gets help. Shows what happens without any care." },
  perfect: {
    name: "Perfect",
    about: "Cheats by knowing every outcome. Shows the most coins anyone could earn.",
  },
};

export type Settings = {
  seed: number;
  policy: Policy;
  eggsADay: number;
  keepers: number;
  nests: number;
  minFrail: number;
  careEffect: number;
  warmDays: number;
  skipChance: number;
  fastWood: boolean;
  drift: number;
  retrainEvery: number;
  window: number;
  /** How much better care works for imprinted eggs than for eggs without a bond. */
  careSpread: number;
  warmLessons: "skip" | "naive" | "correct";
};

export const DEFAULTS: Settings = {
  seed: 1,
  policy: "model",
  eggsADay: 6,
  keepers: 3,
  nests: 10,
  minFrail: 0.4,
  careEffect: 0.7,
  warmDays: 5,
  skipChance: 0.03,
  fastWood: false,
  drift: 0,
  retrainEvery: 0,
  window: 400,
  careSpread: 0,
  warmLessons: "skip",
};

/** Worlds with their own question. Each one starts from the defaults. */
export const WORLDS: { name: string; about: string; settings: Partial<Settings> }[] = [
  {
    name: "Usual",
    about: "A nest saves 70% of the frail eggs, whatever their bond.",
    settings: {},
  },
  {
    name: "Eggs differ",
    about: "Care helps imprinted eggs a lot, and eggs without a bond hardly. Try the explorer.",
    settings: { careEffect: 0.3, careSpread: 0.6 },
  },
  {
    name: "Care is useless",
    about: "Every nest is a waste of wood. Which rule finds out?",
    settings: { careEffect: 0 },
  },
  {
    name: "Changing",
    about: "Scores rise by 1 in 100 days, so what the model learned gets old.",
    settings: { drift: 1 },
  },
];

export type SmallEgg = {
  id: number;
  nest: number | null;
  shares: Shares;
  progress: number;
  shell: number;
};

export type Snapshot = {
  day: number;
  eggs: SmallEgg[];
  nests: number;
  wood: number;
  money: number;
  hatched: Shares;
  saved: number;
  judged: [number, number][];
  newest: { id: number; outcome: number; saved: boolean }[];
  coins: [number, number][];
  learning: [eggs: number, learner: number, model: number][];
  care: Care[];
};

/** What the hatched eggs say about care for one nest bond, and what is really true. */
export type Care = {
  bond: string;
  eggs: number;
  average: number;
  range: [number, number];
  really: number;
};

export type Line = {
  id: number;
  day: number;
  egg: number | null;
  text: string;
  class: number | null;
};

export type EggView = {
  id: number;
  shares: Shares;
  shell: string;
  shellIndex: number;
  bond: string;
  worth: number | null;
  story: Line[];
  known: number;
  checks: number;
  nested: boolean;
  warm: number;
  daysLeft: number;
  opinions: [number, Shares][];
  outcome: number | null;
  saved: boolean;
  scores: (number | null)[];
};

export type Reason = {
  column: number;
  name: string;
  value: string;
  usual: string | null;
  effect: Shares;
};

export type Why = { usual: Shares; shares: Shares; reasons: Reason[] };

export type Branch = {
  from: [number, number];
  to: [number, number];
  eggs: number;
  depth: number;
  leaf: number | null;
};

export type Forest = {
  trees: Branch[][];
  alone: number[];
  together: number[];
  outOfBag: number[];
  testEggs: number;
};

export type Step = { question: string; yes: boolean; value: string };

export type TreeNode = {
  path: boolean[];
  counts: Shares;
  followed: boolean;
  gini: number;
  question: {
    text: string;
    bins: Shares[];
    split: number;
    low: string;
    high: string;
    egg: number | null;
  } | null;
};

export type Tree = {
  crumbs: Step[];
  levels: (TreeNode | null)[][];
  egg: { steps: Step[]; leaf: number; votes: Shares; answer: number; really: number };
};

export type Score = { name: string; accuracy: number[]; confusion: Shares[] };

export type Models = {
  stages: number[];
  real: Score[];
  simulated: Score[];
  importance: [string, number][];
  axes: [number, string][];
};

export type DecisionMap = {
  size: number;
  shares: Shares[];
  dots: [number, number, number][];
};

/** An average, and how far the real one can be from it. */
export type Estimate = [number, number];

export type Rule = {
  policy: Policy;
  nests: number;
  profit: Estimate;
  gain: Estimate;
  saved: Estimate;
  wellUsed: Estimate;
};

export const api = {
  /** Starts over with the same eggs, and goes on until the given day. */
  start: (settings: Settings, day = 0) => invoke<Snapshot>("start", { settings, day }),
  tick: (days: number) => invoke<Snapshot>("tick", { days }),
  configure: (settings: Settings) => invoke<Snapshot>("configure", { settings }),
  egg: (id: number) => invoke<EggView | null>("egg", { id }),
  /** The newest lines about a topic, or about everything. */
  log: (topic: string | null) => invoke<Line[]>("log", { topic }),
  why: (id: number) => invoke<Why | null>("why", { id }),
  /** The guess for an egg if it had these scores. */
  whatIf: (id: number, scores: (number | null)[]) =>
    invoke<Shares | null>("what_if", { id, scores }),
  forest: () => invoke<Forest>("forest"),
  tree: (tree: number, path: boolean[], egg: number) =>
    invoke<Tree | null>("tree", { tree, path, egg }),
  models: () => invoke<Models>("models"),
  decisionMap: (across: number, up: number) =>
    invoke<DecisionMap | null>("decision_map", { across, up }),
  compare: (settings: Settings, repeats: number, days: number) =>
    invoke<Rule[] | null>("compare", { settings, repeats, days }),
  compareProgress: () => invoke<{ done: number; total: number }>("compare_progress"),
  compareStop: () => invoke<void>("compare_stop"),
};

/** The most likely class. */
export function likely(shares: readonly number[]) {
  return shares.indexOf(Math.max(...shares));
}

export function percent(share: number) {
  return `${Math.round(100 * share)}%`;
}

export function whole(value: number) {
  return (Math.round(value) + 0).toLocaleString("en"); // + 0 turns -0 into 0
}
