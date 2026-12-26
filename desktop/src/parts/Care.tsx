import { percent, type Care } from "../api";
import { SMALL } from "./Controls";

/** What the hatchery believes about care, as a band per nest bond, next to the truth. */
export function CareBands({ care, used }: { care: Care[]; used: boolean }) {
  return (
    <div className="grid gap-4">
      <p className={SMALL}>
        Nobody sees if a nest saved an egg: maybe it was fine all along. But every egg that hatches
        after some warm days says a bit more.
      </p>
      <ul className="grid gap-3.5">
        {care.map(({ bond, eggs, average, range: [low, high], really }) => (
          <li
            key={bond}
            className="grid grid-cols-[1fr_auto] gap-y-2"
            title={`90% sure it is between ${percent(low)} and ${percent(high)}`}
          >
            <span>
              {bond === "None" ? "No bond" : bond}{" "}
              <span className="text-faint">
                {eggs} {eggs === 1 ? "egg" : "eggs"}
              </span>
            </span>
            <span className="font-medium">{percent(average)}</span>
            <span className="relative col-span-2 h-2 rounded-pill bg-raised">
              <span
                className="absolute inset-y-0 rounded-pill bg-accent/45 transition-all duration-300"
                style={{ left: percent(low), right: percent(1 - high) }}
              />
              <span
                className="absolute -top-0.5 -ml-1.5 size-3 rounded-full bg-accent-line transition-[left] duration-300"
                style={{ left: percent(average) }}
              />
              <span
                className="absolute -inset-y-1 -ml-px w-0.5 rounded-pill bg-text"
                style={{ left: percent(really) }}
              />
            </span>
          </li>
        ))}
      </ul>
      <div className="flex flex-wrap gap-x-4 gap-y-1 text-[13px] text-muted">
        <span className="flex items-center gap-1.5">
          <i className="size-2.5 rounded-full bg-accent-line" />
          Best guess
        </span>
        <span className="flex items-center gap-1.5">
          <i className="h-2 w-4 rounded-pill bg-accent/45" />
          90% sure
        </span>
        <span className="flex items-center gap-1.5">
          <i className="h-3.5 w-0.5 bg-text" />
          Really
        </span>
      </div>
      <p className={SMALL}>
        {used
          ? "The explorer goes by this. It tries what it is unsure about, and stops with what does not pay."
          : "Only the explorer uses this. The other rules take care for granted."}
      </p>
    </div>
  );
}
