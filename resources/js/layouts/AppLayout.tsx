import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

const links = [
    { href: '/', label: 'Home' },
    { href: '/about', label: 'About' },
];

export default function AppLayout({ children }: { children: ReactNode }) {
    const { name, status } = usePage().props;
    const { url } = usePage();

    return (
        <div className="min-h-screen bg-zinc-50 text-zinc-900">
            <header className="border-b border-zinc-200 bg-white">
                <nav className="mx-auto flex h-14 max-w-3xl items-center justify-between px-6">
                    <Link href="/" className="font-semibold tracking-tight">
                        {name}
                    </Link>
                    <div className="flex gap-6 text-sm">
                        {links.map((link) => (
                            <Link
                                key={link.href}
                                href={link.href}
                                className={
                                    url === link.href
                                        ? 'font-medium text-zinc-900'
                                        : 'text-zinc-500 hover:text-zinc-900'
                                }
                            >
                                {link.label}
                            </Link>
                        ))}
                    </div>
                </nav>
            </header>

            <main className="mx-auto flex max-w-3xl flex-col gap-6 px-6 py-12">
                {status && (
                    <p className="rounded-md border border-green-200 bg-green-50 px-4 py-3 text-sm text-green-800">
                        {status}
                    </p>
                )}
                {children}
            </main>
        </div>
    );
}
