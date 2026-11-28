import '@/assets/styles/tailwind.css'
import '@/assets/styles/main.scss'

import { createPinia } from 'pinia'
import piniaPluginPersistedstate from 'pinia-plugin-persistedstate'
import { createApp } from 'vue'

import App from '@/App.vue'
import { router } from '@/router'
import { initRuntimeHardening } from '@/utils/security'

initRuntimeHardening()

const app = createApp(App)
const pinia = createPinia()

pinia.use(piniaPluginPersistedstate)
app.use(pinia)
app.use(router)
app.mount('#app')
