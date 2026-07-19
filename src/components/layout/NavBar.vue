<script setup lang="ts">
import { useRouter, useRoute } from 'vue-router'
import { useAuthStore } from '@/stores/auth.store'

const router = useRouter()
const route = useRoute()
const auth = useAuthStore()

const navItems = [
  { name: 'Dashboard', path: '/dashboard' },
  { name: 'Markets', path: '/markets' },
  { name: 'News', path: '/news' },
  { name: 'Portfolio', path: '/portfolio' },
]

function navigate(path: string) {
  router.push(path)
}

async function handleLogout() {
  await auth.logout()
  router.push('/login')
}
</script>

<template>
  <nav class="navbar">
    <div class="nav-left">
      <span class="logo">Fincept</span>
      <button
        v-for="item in navItems"
        :key="item.path"
        :class="['nav-btn', { active: route.path === item.path }]"
        @click="navigate(item.path)"
      >
        {{ item.name }}
      </button>
    </div>
    <div class="nav-right">
      <span v-if="auth.loggedIn" class="user-name">{{ auth.username }}</span>
      <button v-if="auth.loggedIn" class="logout-btn" @click="handleLogout">Logout</button>
    </div>
  </nav>
</template>

<style scoped>
.navbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 40px;
  padding: 0 12px;
  background: var(--color-bg-secondary);
  border-bottom: 1px solid var(--color-border);
}
.nav-left {
  display: flex;
  align-items: center;
  gap: 4px;
}
.logo {
  font-weight: 700;
  font-size: 16px;
  margin-right: 12px;
  color: var(--color-accent);
}
.nav-btn {
  padding: 6px 12px;
  border: none;
  border-radius: 4px;
  background: transparent;
  color: var(--color-text-secondary);
  cursor: pointer;
  font-size: 13px;
}
.nav-btn:hover {
  color: var(--color-text-primary);
  background: var(--color-bg-tertiary);
}
.nav-btn.active {
  color: var(--color-accent);
  background: var(--color-bg-tertiary);
}
.nav-right {
  display: flex;
  align-items: center;
  gap: 8px;
}
.user-name {
  font-size: 13px;
  color: var(--color-text-secondary);
}
.logout-btn {
  padding: 4px 8px;
  border: 1px solid var(--color-border);
  border-radius: 4px;
  background: transparent;
  color: var(--color-text-secondary);
  cursor: pointer;
  font-size: 12px;
}
.logout-btn:hover {
  color: var(--color-danger);
  border-color: var(--color-danger);
}
</style>
