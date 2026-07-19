<script setup lang="ts">
import { onMounted } from 'vue'
import { useRouter } from 'vue-router'
import { useAuthStore } from '@/stores/auth.store'
import NavBar from '@/components/layout/NavBar.vue'

const router = useRouter()
const auth = useAuthStore()

onMounted(async () => {
  await auth.restoreSession()
  if (!auth.loggedIn) {
    router.push('/login')
  }
})
</script>

<template>
  <div class="app-shell">
    <NavBar v-if="auth.loggedIn" />
    <main class="app-content">
      <router-view v-slot="{ Component }">
        <Transition name="fade" mode="out-in">
          <component :is="Component" />
        </Transition>
      </router-view>
    </main>
  </div>
</template>

<style scoped>
.app-shell {
  display: flex;
  flex-direction: column;
  height: 100vh;
}
.app-content {
  flex: 1;
  overflow: hidden;
}
</style>
