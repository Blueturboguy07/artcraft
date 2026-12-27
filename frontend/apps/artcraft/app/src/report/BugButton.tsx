import { useEffect, useRef } from "react";
import "./publik-report.js";

/** The bug button of "Report a Bug", for a bar. */
export const BugButton = ({ className }: { className?: string }) => {
  const place = useRef<HTMLSpanElement>(null);
  useEffect(() => PublikReport.mount({ target: place.current }), []);
  return <span ref={place} className={`no-drag ${className ?? ""}`} />;
};
