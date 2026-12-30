import { createContext, useContext } from "react";
import type { Page } from "./App";

/** Một tác vụ đang chạy nền, để thanh bên và lời nhắc khi chuyển tab biết. */
export interface Job {
  label: string;
  page: Page;
}

export const JobContext = createContext<(key: string, job: Job | null) => void>(() => {});

export function useJobReporter() {
  return useContext(JobContext);
}
