import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

const links = [
    { href: '/', label: 'Home' },
    { href: '/blog', label: 'Blog' },
    { href: '/about', label: 'About' },
];

const guestLinks = [
    { href: '/login', label: 'Log in' },
    { href: '/sign-up', label: 'Sign up' },
];

const readerLinks = [
    { href: '/following', label: 'Following' },
    { href: '/books', label: 'Your books' },
    { href: '/support', label: 'Your support' },
];

const writerLinks = [
    { href: '/writing/stories', label: 'Your stories' },
    { href: '/writing/posts', label: 'Your posts' },
    { href: '/writing/tiers', label: 'Your tiers' },
    { href: '/writing/supporters', label: 'Supporters' },
    { href: '/writing/donations', label: 'Donations' },
    { href: '/writing/payments', label: 'Payments' },
    { href: '/writer-profile/edit', label: 'Writer profile' },
];

const adminLinks = [{ href: '/admin/payments', label: 'All payments' }];

export default function AppLayout({ children }: { children: ReactNode }) {
    const { name, auth, status } = usePage().props;
    const path = usePage().url.split('?')[0];

    const menuLink = (link: { href: string; label: string }) => (
        <Link
            key={link.href}
            href={link.href}
            className={
                path === link.href || path.startsWith(`${link.href}/`)
                    ? 'font-medium text-zinc-900'
                    : 'text-zinc-500 hover:text-zinc-900'
            }
        >
            {link.label}
        </Link>
    );

    return (
        <div className="min-h-screen bg-zinc-50 text-zinc-900">
            <header className="border-b border-zinc-200 bg-white">
                <nav aria-label="Site" className="mx-auto flex h-14 max-w-3xl items-center justify-between px-6">
                    <Link href="/" className="font-semibold tracking-tight">
                        {name}
                    </Link>
                    <div className="flex items-center gap-6 text-sm">
                        {[...links, ...(auth.user ? readerLinks : guestLinks)].map(menuLink)}
                        {auth.user && (
                            <>
                                <span className="font-medium">{auth.user.name}</span>
                                <Link
                                    href="/logout"
                                    method="post"
                                    as="button"
                                    className="cursor-pointer text-zinc-500 hover:text-zinc-900"
                                >
                                    Log out
                                </Link>
                            </>
                        )}
                    </div>
                </nav>
                {auth.user?.is_writer && (
                    <nav aria-label="Writing" className="border-t border-zinc-200">
                        <div className="mx-auto flex h-11 max-w-3xl items-center gap-6 px-6 text-sm">
                            {writerLinks.map(menuLink)}
                        </div>
                    </nav>
                )}
                {auth.user?.is_admin && (
                    <nav aria-label="Admin" className="border-t border-zinc-200">
                        <div className="mx-auto flex h-11 max-w-3xl items-center gap-6 px-6 text-sm">
                            <span className="text-zinc-500">Admin</span>
                            {adminLinks.map(menuLink)}
                        </div>
                    </nav>
                )}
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
