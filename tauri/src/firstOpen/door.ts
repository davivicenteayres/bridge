export type Account = "github" | "google";

export type LoginDoor = { enter: (account: Account) => Promise<void> };

export async function loginDoor(): Promise<LoginDoor | null> {
  if (!import.meta.env.DEV) return null;
  return (await import("./testLogin.ts")).testLogin;
}
