import { EditorShell } from "@/features/editor";

// Routes stay thin: compose features, no logic here.
export default function Home() {
  return <EditorShell />;
}
