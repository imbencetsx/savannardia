import { paths } from "ardia/fs";

export const onMac = paths().homeDir?.startsWith("/Users/") ?? true;
export const onWindows = /^[A-Za-z]:/.test(paths().homeDir ?? "");
