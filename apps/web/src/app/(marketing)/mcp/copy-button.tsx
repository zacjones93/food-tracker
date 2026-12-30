"use client";

import { useState } from "react";
import { Check, Copy } from "lucide-react";
import { Button } from "@/components/ui/button";

export function CopyButton({ text, label }: { text: string; label?: string }) {
  const [status, setStatus] = useState<"ready" | "copied" | "manual">("ready");

  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      setStatus("copied");
      setTimeout(() => setStatus("ready"), 2200);
    } catch {
      setStatus("manual");
    }
  }

  return (
    <>
      <Button
        type="button"
        onClick={copy}
        size="sm"
        variant={label ? "mystic" : "secondary"}
        aria-live="polite"
      >
        {status === "copied" ? <Check /> : <Copy />}
        {status === "copied" ? "Copied" : (label ?? "Copy")}
      </Button>
      {status === "manual" && (
        <textarea
          aria-label="Select and copy manually"
          className="mt-2 block w-full rounded border bg-background p-2 font-mono text-xs text-foreground"
          readOnly
          value={text}
          onFocus={(event) => event.target.select()}
        />
      )}
    </>
  );
}
