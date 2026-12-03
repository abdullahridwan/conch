// Typed wrappers around the Rust commands and events (LOCAL-AI-APP.md Step 10).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type Status = "setup" | "loading" | "ready" | "waiting" | "unsupported";

export interface Chat {
  id: string;
  title: string;
  updated_at: number;
}

export interface Message {
  id: string;
  chat_id: string;
  role: "user" | "assistant";
  content: string;
  thinking_ms: number | null;
  status: "complete" | "streaming" | "stopped" | "failed";
  created_at: number;
}

export interface Sent {
  chat_id: string;
  generation_id: string;
}

export const api = {
  status: () => invoke<{ status: Status; installed: boolean; model: string | null }>("get_status"),
  listChats: () => invoke<Chat[]>("list_chats"),
  messages: (chatId: string) => invoke<Message[]>("get_messages", { chatId }),
  thinking: (messageId: string) => invoke<string | null>("get_thinking", { messageId }),
  send: (chatId: string | null, text: string) => invoke<Sent>("send_message", { chatId, text }),
  stop: (generationId: string) => invoke<void>("stop", { generationId }),
  answerNow: (generationId: string) => invoke<void>("answer_now", { generationId }),
  deleteChat: (chatId: string) => invoke<void>("delete_chat", { chatId }),
  windowButtons: (visible: boolean) => invoke<void>("set_window_buttons", { visible }),
  deleteAll: () => invoke<void>("delete_all_chats"),
};

export type Events = {
  status_changed: { status: Status };
  setup_progress: [number, number];
  setup_failed: string;
  thinking_started: string;
  answer_delta: [string, string];
  message_finished: [string, string, string];
  message_failed: [string, string];
};

export function on<K extends keyof Events>(name: K, handler: (payload: Events[K]) => void): Promise<UnlistenFn> {
  return listen<Events[K]>(name, (e) => handler(e.payload));
}
