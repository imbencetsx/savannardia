import { paths } from "ardia/fs";

export const onMac = paths().homeDir?.startsWith("/Users/") ?? true;
