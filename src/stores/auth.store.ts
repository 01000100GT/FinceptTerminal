import { defineStore } from 'pinia'
import { ref } from 'vue'
import { invoke } from '@tauri-apps/api/core'

export interface AuthState {
  logged_in: boolean
  username: string | null
  token: string | null
}

export const useAuthStore = defineStore('auth', () => {
  const loggedIn = ref(false)
  const username = ref<string | null>(null)
  const loading = ref(false)
  const error = ref<string | null>(null)

  async function login(user: string, password: string) {
    loading.value = true
    error.value = null
    try {
      const res = await invoke<AuthState>('login', { username: user, password })
      loggedIn.value = res.logged_in
      username.value = res.username
    } catch (e) {
      error.value = String(e)
      loggedIn.value = false
    } finally {
      loading.value = false
    }
  }

  async function logout() {
    await invoke<AuthState>('logout')
    loggedIn.value = false
    username.value = null
  }

  async function restoreSession() {
    const res = await invoke<AuthState>('get_session')
    loggedIn.value = res.logged_in
    username.value = res.username
  }

  return { loggedIn, username, loading, error, login, logout, restoreSession }
})
