import { useEffect, useState } from "react";
import { api, COLORS, type Line, type Snapshot } from "../api";
import { SMALL } from "./Controls";
import { Dot } from "./Shares";

const TOPICS = [
  { value: null, name: "All" },
  { value: "nests", name: "Nests" },
  { value: "hatched", name: "Hatched" },
  { value: "checks", name: "Checks" },
  { value: "arrivals", name: "Arrivals" },
  { value: "supplies", name: "Supplies" },
];

/** Everything that happened, the newest first. Follows the hatchery while it runs. */
export function Log({
  snapshot,
  onSelect,
}: {
  snapshot: Snapshot;
  onSelect: (id: number) => void;
}) {
  const [topic, setTopic] = useState<string | null>(null);
  const [lines, setLines] = useState<Line[]>([]);
  useEffect(() => {
    let old = false;
    api.log(topic).then((lines) => !old && setLines(lines));
    return () => {
      old = true;
    };
  }, [topic, snapshot]);
  return (
    <>
      <div className="flex flex-wrap gap-1.5" role="radiogroup" aria-label="What to show">
        {TOPICS.map(({ value, name }) => (
          <button
            key={name}
            role="radio"
            aria-checked={value === topic}
            className="h-7 rounded-pill bg-raised px-3 text-[13px] text-muted transition-colors duration-150 hover:bg-hover hover:text-text aria-checked:bg-accent-bg aria-checked:text-accent-fg"
            onClick={() => setTopic(value)}
          >
            {name}
          </button>
        ))}
      </div>
      {lines.length === 0 ? (
        <p className={SMALL}>Nothing yet.</p>
      ) : (
        <Lines lines={lines} onSelect={onSelect} />
      )}
    </>
  );
}

/** Lines of the log. The day only shows when it changes. */
export function Lines(props: {
  lines: Line[];
  /** They are all about one egg, so there is no need to name it. */
  sameEgg?: boolean;
  onSelect?: (id: number) => void;
}) {
  const { lines, sameEgg, onSelect } = props;
  const words = (text: string) =>
    sameEgg ? text.replace(/^Egg \d+ ./, (start) => start.at(-1)!.toUpperCase()) : text;
  return (
    <ol className="-mx-2 grid grid-cols-[minmax(0,1fr)] text-[13px]">
      {lines.map((line, i) => {
        const day = Math.floor(line.day);
        const same = i > 0 && Math.floor(lines[i - 1].day) === day;
        const content = (
          <>
            <span className="text-faint">{!same && `Day ${day}`}</span>
            <span className="pt-[1px]">
              <Dot color={line.class === null ? "var(--line)" : COLORS[line.class]} />
            </span>
            <span className={`text-pretty ${line.class === null ? "text-muted" : ""}`}>
              {words(line.text)}
            </span>
          </>
        );
        const className =
          "grid w-full grid-cols-[52px_8px_minmax(0,1fr)] gap-x-2 rounded-lg px-2 py-1 text-left";
        return (
          <li key={line.id}>
            {line.egg !== null && onSelect ? (
              <button
                className={`${className} hover:bg-hover`}
                onClick={() => onSelect(line.egg!)}
                title="Look at this egg"
              >
                {content}
              </button>
            ) : (
              <div className={className}>{content}</div>
            )}
          </li>
        );
      })}
    </ol>
  );
}
