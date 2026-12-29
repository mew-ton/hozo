/** 組み込みの Temporal。Temporal を持たない Node.js では undefined。 */
export const Temporal = globalThis.Temporal;
export declare namespace Temporal {
  type ZonedDateTime = globalThis.Temporal.ZonedDateTime;
  type Duration = globalThis.Temporal.Duration;
  type PlainDate = globalThis.Temporal.PlainDate;
  type PlainTime = globalThis.Temporal.PlainTime;
}
