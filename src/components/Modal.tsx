import type { ReactNode } from "react"
import { TextAttributes } from "@opentui/core"
import { c } from "../theme.ts"

interface ModalProps {
  title: string
  accent?: string
  width: number
  children: ReactNode
  /** Rendered dim at the bottom of the frame. */
  hint?: string
}

/**
 * A centred overlay. Sits above the whole app on its own z-layer and dims
 * everything behind it.
 */
export function Modal({ title, accent = c.accent, width, children, hint }: ModalProps) {
  return (
    <box
      style={{
        position: "absolute",
        top: 0,
        left: 0,
        right: 0,
        bottom: 0,
        zIndex: 100,
        alignItems: "center",
        justifyContent: "center",
      }}
    >
      <box
        style={{
          width,
          flexDirection: "column",
          border: true,
          borderStyle: "rounded",
          borderColor: accent,
          backgroundColor: c.panelAlt,
          paddingLeft: 2,
          paddingRight: 2,
          paddingTop: 1,
          paddingBottom: 1,
        }}
        title={` ${title} `}
        titleColor={accent}
      >
        {children}
        {hint ? (
          <box style={{ marginTop: 1 }}>
            <text>
              <span fg={c.faint}>{hint}</span>
            </text>
          </box>
        ) : null}
      </box>
    </box>
  )
}

export function FieldLabel({ children, active }: { children: string; active?: boolean }) {
  return (
    <text>
      <span fg={active ? c.accent : c.dim} attributes={TextAttributes.BOLD}>
        {children}
      </span>
    </text>
  )
}

export function ErrorLine({ message }: { message: string | null }) {
  if (!message) return <box style={{ height: 1 }} />
  return (
    <box style={{ height: 1 }}>
      <text>
        <span fg={c.red}>{message}</span>
      </text>
    </box>
  )
}
