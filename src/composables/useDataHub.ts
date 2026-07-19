import { ref, onMounted, onUnmounted, type Ref } from 'vue'
import { listen } from '@tauri-apps/api/event'

export interface DataMessage {
  topic: string
  payload: unknown
  timestamp: number
}

export function useDataHub<T = unknown>(topic: string): Ref<T | null> {
  const data = ref<T | null>(null) as Ref<T | null>

  onMounted(async () => {
    const unlisten = await listen<DataMessage>('datahub:message', (event) => {
      if (event.payload.topic === topic || matchPattern(topic, event.payload.topic)) {
        data.value = event.payload.payload as T
      }
    })

    onUnmounted(() => {
      unlisten()
    })
  })

  return data
}

function matchPattern(pattern: string, topic: string): boolean {
  if (pattern.endsWith('*')) {
    const prefix = pattern.slice(0, -1)
    return topic.startsWith(prefix)
  }
  return pattern === topic
}
