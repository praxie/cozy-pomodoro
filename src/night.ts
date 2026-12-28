export type Choice = "auto" | "day" | "night";

/** "auto" follows the clock: night from 7 PM to 7 AM. */
export const isNight = (choice: Choice, hour: number) => choice === "night" || (choice === "auto" && (hour >= 19 || hour < 7));
