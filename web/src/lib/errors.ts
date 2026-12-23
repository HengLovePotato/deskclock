import { ApiError } from "../api/client";

/** The API's message for one form field, if the last request rejected it. */
export function fieldError(error: unknown, field: string): string | undefined {
  return error instanceof ApiError ? error.fields[field] : undefined;
}
