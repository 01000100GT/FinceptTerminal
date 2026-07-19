import { ref, watch, onMounted, onUnmounted, type Ref } from 'vue'
import { listen } from '@tauri-apps/api/event'

export interface DataMessage {
  topic: string
  payload: unknown
  timestamp: number
}

export function useDataHub<T = unknown>(topic: string | Ref<string>): Ref<T | null> {
  const data = ref<T | null>(null) as Ref<T | null>
  let unlisten: (() => void) | null = null

  const topicRef = typeof topic === 'string' ? ref(topic) : topic

  async function subscribe(t: string) {
    if (unlisten) {
      unlisten()
      unlisten = null
    }

    unlisten = await listen<DataMessage>('datahub:message', (event) => {
      if (event.payload.topic === t || matchPattern(t, event.payload.topic)) {
        data.value = event.payload.payload as T
      }
    })
  }

  watch(topicRef, (newTopic) => {
    subscribe(newTopic)
  }, { immediate: true })

  onUnmounted(() => {
    if (unlisten) unlisten()
  })

  return data
}

export function useDataHubPattern<T = unknown>(pattern: string): Ref<T | null> {
  const data = ref<T | null>(null) as Ref<T | null>

  onMounted(async () => {
    const unsub = await listen<DataMessage>('datahub:message', (event) => {
      if (matchPattern(pattern, event.payload.topic)) {
        data.value = event.payload.payload as T
      }
    })
    onUnmounted(() => { unsub() })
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
