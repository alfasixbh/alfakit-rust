import { Head, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

export default function Login({ brand }: { brand: string }) {
    const form = useForm({ email: '', password: '', remember: false });

    const submit = (event: FormEvent) => {
        event.preventDefault();
        form.post('/admin/login', { onFinish: () => form.reset('password') });
    };

    return (
        <main className="flex min-h-screen items-center justify-center bg-neutral-50 px-4 dark:bg-neutral-950">
            <Head title="Sign in" />
            <form
                onSubmit={submit}
                className="w-full max-w-sm space-y-4 rounded-xl border bg-white p-6 shadow-sm dark:bg-neutral-900"
            >
                <h1 className="text-xl font-semibold">Sign in to {brand}</h1>
                <label className="block space-y-1 text-sm">
                    <span>Email</span>
                    <input
                        type="email"
                        autoComplete="username"
                        value={form.data.email}
                        onChange={(event) => form.setData('email', event.target.value)}
                        className="w-full rounded-md border px-3 py-2"
                        aria-invalid={form.errors.email ? true : undefined}
                    />
                    {form.errors.email && <span className="text-red-600">{form.errors.email}</span>}
                </label>
                <label className="block space-y-1 text-sm">
                    <span>Password</span>
                    <input
                        type="password"
                        autoComplete="current-password"
                        value={form.data.password}
                        onChange={(event) => form.setData('password', event.target.value)}
                        className="w-full rounded-md border px-3 py-2"
                    />
                    {form.errors.password && <span className="text-red-600">{form.errors.password}</span>}
                </label>
                <button
                    type="submit"
                    disabled={form.processing}
                    className="w-full rounded-md bg-neutral-900 px-3 py-2 text-sm font-medium text-white disabled:opacity-50 dark:bg-white dark:text-neutral-900"
                >
                    Sign in
                </button>
            </form>
        </main>
    );
}
