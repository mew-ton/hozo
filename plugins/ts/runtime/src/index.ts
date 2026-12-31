export { ambient, array, boolean, float, int, literal, optional, scalar, string, unknown, type Codec, type ScalarCodec, type Unknown } from "./codec.js";
export { classify, classifyAsync, unwritten } from "./classify.js";
export { Date, DateTime, Duration, Time, date, datetime, duration, time } from "./dates.js";
export { CaseError, ClassificationError, Exception, Unwritten } from "./exception.js";
export * as json from "./json.js";
export { byFields, index, literals, marked, model, union, unreadableUnion as unreadable, type Reader } from "./shapes.js";
export { Temporal } from "./temporal.js";
export { TestFailure, expectAmong, expectCalls, expectCase, expectNotCaught, expectThrown, thrownBy, type Case } from "./testing.js";
export * as temporal from "./temporal-codecs.js";
export { JsonError, JsonNumber } from "./tree.js";

declare const scalarBrand: unique symbol;

/** scalar の型: 元の型 B に、scalar の FQN F で区別する印を足した型。 */
export type Scalar<B, F extends string> = B & { readonly [scalarBrand]: F };

/** インデックスの model の型。 */
export type Index<K extends string, V> = Record<K, V>;
