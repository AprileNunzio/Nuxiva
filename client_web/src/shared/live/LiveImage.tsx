import React, { useEffect, useRef, useState } from 'react';

interface LiveImageProps {
  readonly src: string;
  readonly alt: string;
  readonly className?: string;
  readonly style?: React.CSSProperties;
  readonly onError?: () => void;
  readonly onReady?: () => void;
}

export const LiveImage: React.FC<LiveImageProps> = ({ src, alt, className, style, onError, onReady }) => {
  const [shown, setShown] = useState<string | null>(null);
  const callbacks = useRef({ onError, onReady });
  callbacks.current = { onError, onReady };

  useEffect(() => {
    if (src === shown) {
      return;
    }
    let cancelled = false;
    const loader = new Image();
    loader.decoding = 'async';
    loader.onload = () => {
      const finish = () => {
        if (!cancelled) {
          setShown(src);
          callbacks.current.onReady?.();
        }
      };
      if (typeof loader.decode === 'function') {
        loader.decode().then(finish, finish);
      } else {
        finish();
      }
    };
    loader.onerror = () => {
      if (!cancelled) {
        callbacks.current.onError?.();
      }
    };
    loader.src = src;
    return () => {
      cancelled = true;
      loader.onload = null;
      loader.onerror = null;
    };
  }, [src, shown]);

  if (shown === null) {
    return <span aria-hidden="true" className={className} style={{ ...style, visibility: 'hidden' }} />;
  }
  return <img src={shown} alt={alt} className={className} style={style} draggable={false} />;
};
