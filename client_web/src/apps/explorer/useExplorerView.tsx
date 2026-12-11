import React, { useCallback, useEffect, useMemo, useState } from 'react';
import { useOSApp, useWindowToolbar } from '../../app_shell/window_manager/WindowContext';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { useAssistantIdentity } from '../../shared/identity/IdentityContext';
import { useOSFileUpload } from '../shared/kit';
import {
  fetchSharesOverview,
  fetchShareFiles,
  createFolder,
  uploadShareFile,
  ShareFileItem,
  SharesOverviewResponse,
} from './api';
import {
  Folder,
  FileText,
  Globe,
  Box,
  Code,
  Share2,
  Music,
  Video,
  Image as ImageIcon,
  File,
} from 'lucide-react';

export function useExplorerView() {
  const { t, lang } = useScopedI18n('apps/explorer');
  const os = useOSApp();
  const assistant = useAssistantIdentity();

  const [overview, setOverview] = useState<SharesOverviewResponse | null>(null);
  const [subpath, setSubpath] = useState<string>('');
  const [items, setItems] = useState<readonly ShareFileItem[]>([]);
  const [uncPath, setUncPath] = useState<string>('');
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [selectedItem, setSelectedItem] = useState<ShareFileItem | null>(null);
  const [openFile, setOpenFile] = useState<ShareFileItem | null>(null);
  const [viewMode, setViewMode] = useState<'grid' | 'list'>('grid');
  const [copiedUnc, setCopiedUnc] = useState(false);

  const [creatingFolder, setCreatingFolder] = useState(false);
  const [newFolderName, setNewFolderName] = useState('');
  const [folderModalOpen, setFolderModalOpen] = useState(false);

  const [isUploading, setIsUploading] = useState(false);
  const [uploadStatus, setUploadStatus] = useState<string | null>(null);
  const [uploadProgress, setUploadProgress] = useState<number | null>(null);

  const loadOverview = useCallback(async () => {
    try {
      const data = await fetchSharesOverview();
      setOverview(data);
      if (!subpath && data.folders.length > 0) {
        setSubpath(data.folders[0].name);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : t('loading_contents'));
    }
  }, [subpath, t]);

  const loadFiles = useCallback(async (path: string) => {
    setLoading(true);
    setError(null);
    try {
      const res = await fetchShareFiles(path);
      setItems(res.items);
      setUncPath(res.unc);
    } catch (err) {
      setError(err instanceof Error ? err.message : t('loading_contents'));
    } finally {
      setLoading(false);
    }
  }, [t]);

  useEffect(() => {
    void loadOverview();
  }, [loadOverview]);

  useEffect(() => {
    if (subpath !== undefined) {
      void loadFiles(subpath);
      setSelectedItem(null);
    }
  }, [subpath, loadFiles]);

  const handleUploadFiles = useCallback(
    async (files: File[]) => {
      if (!files.length) return;
      setIsUploading(true);
      setUploadStatus(t('uploading_files'));
      setUploadProgress(10);
      try {
        for (let i = 0; i < files.length; i++) {
          await uploadShareFile(subpath, files[i]);
          setUploadProgress(Math.round(((i + 1) / files.length) * 100));
        }
        setUploadStatus(t('upload_success'));
        setTimeout(() => {
          setIsUploading(false);
          setUploadStatus(null);
          setUploadProgress(null);
          void loadFiles(subpath);
        }, 1500);
      } catch (err) {
        setUploadStatus(err instanceof Error ? err.message : t('viewer_error'));
        setTimeout(() => {
          setIsUploading(false);
          setUploadStatus(null);
          setUploadProgress(null);
        }, 3000);
      }
    },
    [subpath, loadFiles, t]
  );

  const { openPicker, fileInput } = useOSFileUpload(handleUploadFiles);

  useEffect(() => {
    const rootName = assistant.name || 'Nuxiva';
    const crumbs: Array<{ id: string; label: string; onClick?: () => void }> = [
      {
        id: 'root',
        label: rootName,
        onClick: () => {
          setSubpath('');
          setOpenFile(null);
        },
      },
    ];

    if (subpath) {
      const parts = subpath.split('/').filter(Boolean);
      let accumulated = '';
      parts.forEach((part, index) => {
        accumulated = accumulated ? `${accumulated}/${part}` : part;
        const targetPath = accumulated;
        const isLast = index === parts.length - 1 && !openFile;
        crumbs.push({
          id: targetPath,
          label: part,
          onClick: isLast
            ? undefined
            : () => {
                setSubpath(targetPath);
                setOpenFile(null);
              },
        });
      });
    }

    if (openFile) {
      crumbs.push({
        id: openFile.name,
        label: openFile.name,
      });
    }

    os.setBreadcrumbs?.(crumbs);
  }, [assistant.name, subpath, openFile, os]);

  useEffect(() => {
    os.setStatus({
      connected: overview?.active === 'active',
      itemCount: items.length,
      details: overview?.windows ? `SMB: ${overview.windows}` : t('samba_smb'),
    });
  }, [overview, items.length, os, t]);

  useWindowToolbar(
    useCallback(
      (id: string, value?: string) => {
        if (id === 'search') {
          os.setSearchQuery(value || '');
        }
        if (id === 'refresh') {
          void loadOverview();
          void loadFiles(subpath);
        }
        if (id === 'new_folder') {
          setFolderModalOpen(true);
        }
        if (id === 'upload') {
          openPicker();
        }
      },
      [loadOverview, loadFiles, subpath, openPicker, os]
    )
  );

  const searchQuery = (os.searchQuery || '').trim().toLowerCase();
  const filteredItems = useMemo(() => {
    if (!searchQuery) return items;
    return items.filter((item) => item.name.toLowerCase().includes(searchQuery));
  }, [items, searchQuery]);

  const handleCopyUnc = async (textToCopy: string) => {
    try {
      await navigator.clipboard.writeText(textToCopy);
      setCopiedUnc(true);
      setTimeout(() => setCopiedUnc(false), 2000);
    } catch {
    }
  };

  const handleCreateFolder = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newFolderName.trim()) return;
    setCreatingFolder(true);
    try {
      await createFolder(subpath, newFolderName.trim());
      setNewFolderName('');
      setFolderModalOpen(false);
      await loadFiles(subpath);
    } catch (err) {
      alert(err instanceof Error ? err.message : t('viewer_error'));
    } finally {
      setCreatingFolder(false);
    }
  };

  const getFolderIcon = (name: string) => {
    if (name.includes('Documenti')) return <FileText className="h-4 w-4 text-blue-500" />;
    if (name.includes('Siti')) return <Globe className="h-4 w-4 text-indigo-500" />;
    if (name.includes('3D')) return <Box className="h-4 w-4 text-amber-500" />;
    if (name.includes('Codice')) return <Code className="h-4 w-4 text-emerald-500" />;
    if (name.includes('Scambio')) return <Share2 className="h-4 w-4 text-purple-500" />;
    if (name.includes('Musica')) return <Music className="h-4 w-4 text-rose-500" />;
    return <Folder className="h-4 w-4 text-amber-500" />;
  };

  const getFileIcon = (item: ShareFileItem) => {
    if (item.is_dir) return <Folder className="h-5 w-5 text-amber-500" />;
    const ext = item.ext.toLowerCase();
    if (['.png', '.jpg', '.jpeg', '.gif', '.svg', '.webp'].includes(ext)) {
      return <ImageIcon className="h-5 w-5 text-emerald-600" />;
    }
    if (ext === '.pdf') {
      return <FileText className="h-5 w-5 text-rose-600" />;
    }
    if (['.mp3', '.wav', '.ogg', '.m4a', '.flac'].includes(ext)) {
      return <Music className="h-5 w-5 text-purple-600" />;
    }
    if (['.mp4', '.webm'].includes(ext)) {
      return <Video className="h-5 w-5 text-blue-600" />;
    }
    if (['.stl', '.obj', '.glb', '.gltf'].includes(ext)) {
      return <Box className="h-5 w-5 text-amber-600" />;
    }
    if (['.py', '.js', '.ts', '.tsx', '.jsx', '.html', '.css', '.json', '.sh'].includes(ext)) {
      return <Code className="h-5 w-5 text-indigo-600" />;
    }
    return <File className="h-5 w-5 text-slate-500" />;
  };

  const sidebarItems = useMemo(() => {
    if (!overview?.folders) return [];
    return overview.folders.map((folder) => ({
      id: folder.name,
      label: folder.name,
      icon: getFolderIcon(folder.name),
      count: folder.count,
    }));
  }, [overview]);

  const activeSidebarId = useMemo(() => {
    const rootFolder = subpath.split('/')[0] || '';
    return rootFolder;
  }, [subpath]);

  const navigateUp = () => {
    if (!subpath) return;
    const parts = subpath.split('/').filter(Boolean);
    parts.pop();
    setSubpath(parts.join('/'));
  };

  return {
    t,
    lang,
    os,
    assistant,
    overview,
    setOverview,
    subpath,
    setSubpath,
    items,
    setItems,
    uncPath,
    setUncPath,
    loading,
    setLoading,
    error,
    setError,
    selectedItem,
    setSelectedItem,
    openFile,
    setOpenFile,
    viewMode,
    setViewMode,
    copiedUnc,
    setCopiedUnc,
    creatingFolder,
    setCreatingFolder,
    newFolderName,
    setNewFolderName,
    folderModalOpen,
    setFolderModalOpen,
    isUploading,
    setIsUploading,
    uploadStatus,
    setUploadStatus,
    uploadProgress,
    setUploadProgress,
    loadOverview,
    loadFiles,
    handleUploadFiles,
    openPicker,
    fileInput,
    searchQuery,
    filteredItems,
    handleCopyUnc,
    handleCreateFolder,
    getFolderIcon,
    getFileIcon,
    sidebarItems,
    activeSidebarId,
    navigateUp,
  };
}

export type ExplorerState = ReturnType<typeof useExplorerView>;
