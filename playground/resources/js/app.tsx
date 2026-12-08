import '../css/app.css';
import { createAlfakit } from '@alfakit/react';
import { router } from '@inertiajs/react';
import Error from './pages/Error';
import Login from './pages/Auth/Login';
import Welcome from './pages/Welcome';

// AlfaKit renders the panel pages (`Alfakit/Page`); the app's own pages are listed here.
void createAlfakit({
    pages: { 'Auth/Login': Login, Error, Welcome },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
