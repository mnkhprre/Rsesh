import { createApp } from 'vue';
import App from './App.vue';
import './app.css';
import {
  applyStartupPreferences,
  loadApplicationPreferences,
} from './application-preferences.js';

function mountApp() {
  try {
    const startupPreferences = loadApplicationPreferences();
    applyStartupPreferences(startupPreferences);
    const app = createApp(App, { startupPreferences });
    app.config.errorHandler = (err, instance, info) => {
      console.error('Vue error:', err, info);
      // Show error in DOM
      const el = document.getElementById('app');
      if (el) {
        el.innerHTML = `<div style="color:red;padding:20px;font-family:monospace;">
          <h2>Vue Error</h2>
          <pre>${err.message || err}</pre>
          <pre>${info}</pre>
        </div>`;
      }
    };
    
    app.mount('#app');
    console.log('JSesh Vue app mounted successfully');
  } catch (err) {
    console.error('Failed to mount Vue app:', err);
    const el = document.getElementById('app');
    if (el) {
      el.innerHTML = `<div style="color:red;padding:20px;font-family:monospace;">
        <h2>Mount Error</h2>
        <pre>${err.message || err}</pre>
      </div>`;
    }
  }
}

// Mount immediately or on DOMContentLoaded
if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', mountApp);
} else {
  mountApp();
}