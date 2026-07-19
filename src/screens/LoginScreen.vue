<script setup lang="ts">
import { ref, onMounted } from 'vue'
import { useRouter } from 'vue-router'
import { useAuthStore } from '@/stores/auth.store'

const router = useRouter()
const auth = useAuthStore()
const username = ref('')
const password = ref('')

onMounted(async () => {
  await auth.restoreSession()
  if (auth.loggedIn) {
    router.push('/markets')
  }
})

async function handleLogin() {
  await auth.login(username.value, password.value)
  if (auth.loggedIn) {
    router.push('/markets')
  }
}
</script>

<template>
  <div class="login-screen">
    <div class="login-card">
      <h1>Fincept Terminal</h1>
      <p class="subtitle">Sign in to continue</p>
      <form @submit.prevent="handleLogin">
        <div class="field">
          <input
            v-model="username"
            type="text"
            placeholder="Username"
            class="input"
            required
          />
        </div>
        <div class="field">
          <input
            v-model="password"
            type="password"
            placeholder="Password"
            class="input"
            required
          />
        </div>
        <p v-if="auth.error" class="error">{{ auth.error }}</p>
        <button type="submit" class="btn-primary" :disabled="auth.loading">
          {{ auth.loading ? 'Signing in...' : 'Sign In' }}
        </button>
      </form>
    </div>
  </div>
</template>

<style scoped>
.login-screen {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 100vh;
  background: var(--color-bg-primary);
}
.login-card {
  background: var(--color-bg-secondary);
  border: 1px solid var(--color-border);
  border-radius: 12px;
  padding: 40px;
  width: 360px;
}
h1 {
  font-size: 24px;
  margin-bottom: 4px;
}
.subtitle {
  color: var(--color-text-secondary);
  margin-bottom: 24px;
  font-size: 14px;
}
.field {
  margin-bottom: 12px;
}
.input {
  width: 100%;
  padding: 10px 12px;
  border: 1px solid var(--color-border);
  border-radius: 6px;
  background: var(--color-bg-primary);
  color: var(--color-text-primary);
  font-size: 14px;
  box-sizing: border-box;
}
.input:focus {
  outline: none;
  border-color: var(--color-accent);
}
.btn-primary {
  width: 100%;
  padding: 10px;
  border: none;
  border-radius: 6px;
  background: var(--color-accent);
  color: #fff;
  cursor: pointer;
  font-size: 14px;
  font-weight: 500;
  margin-top: 8px;
}
.btn-primary:disabled {
  opacity: 0.6;
}
.error {
  color: var(--color-danger);
  font-size: 13px;
  margin: 8px 0;
}
</style>
