import { loadStripe } from '@stripe/stripe-js';
import { useEffect, useRef, useState } from 'react';

interface Props {
    stripeKey: string;
    clientSecret: string;
}

/** Stripe draws its own form into the page. The card details never reach this site. */
export default function EmbeddedCheckout({ stripeKey, clientSecret }: Props) {
    const form = useRef<HTMLDivElement>(null);
    const [failed, setFailed] = useState(false);

    useEffect(() => {
        let gone = false;
        let checkout: { destroy(): void } | undefined;

        loadStripe(stripeKey)
            .then((stripe) => stripe?.createEmbeddedCheckoutPage({ clientSecret }))
            .then((created) => {
                if (!created) {
                    setFailed(true);
                } else if (gone || !form.current) {
                    created.destroy();
                } else {
                    checkout = created;
                    created.mount(form.current);
                }
            })
            .catch(() => setFailed(true));

        return () => {
            gone = true;
            checkout?.destroy();
        };
    }, [stripeKey, clientSecret]);

    return (
        <>
            {failed && (
                <p role="alert" className="rounded-lg border border-red-200 bg-red-50 p-4 text-red-800">
                    The payment form could not be loaded. Load this page again to try once more.
                </p>
            )}
            <div ref={form} className="overflow-hidden rounded-lg border border-zinc-200 bg-white" />
        </>
    );
}
