import type { z } from "zod";

/**
 * A type guard from a schema, for an object used in place (a module, a port):
 * the guard checks it without making a parsed copy, so its functions keep
 * their identity and their `this`.
 */
export function createGuard<Schema extends z.ZodType>(schema: Schema) {
  return (value: unknown): value is z.infer<Schema> => schema.safeParse(value).success;
}
