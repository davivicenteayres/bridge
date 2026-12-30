import type { LoginDoor } from "./door.ts";

export const TEST_LOGIN = "bridge-test-login-never-ships";

export const testLogin: LoginDoor = {
  enter: async (account) => {
    document.documentElement.dataset["testLogin"] = `${TEST_LOGIN}:${account}`;
  },
};
